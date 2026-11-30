package com.vanwaaij.dunlin.audio

import uniffi.dunlin_ffi.PcmSinkCallback
import uniffi.dunlin_ffi.SinkException
import kotlin.math.roundToInt

/**
 * The engine's output on Android: a [PcmSinkCallback] over a [PcmOutput].
 *
 * Everything the Rust side promises about this object is in the phase 9g report, §4 and §7,
 * and the three that shape this file are:
 *
 * 1. **every call arrives on the engine's own playback thread**, already attached to the
 *    JVM by JNA. There is no `Looper`, blocking is allowed, and nothing here may call back
 *    into the core.
 * 2. **blocking is the back-pressure.** `write` returns the number of samples accepted and
 *    the engine retries the rest; `0` is a legal answer and not an error. So this writes in
 *    blocking mode (the device applies the back-pressure) but only for [WRITE_BUDGET_MS] at
 *    a time, because the same thread serves pause and seek between buffers — a write that
 *    blocks for a whole buffer is a pause that is a whole buffer late.
 * 3. **only [SinkException] may leave this object.** Any other exception reaches UniFFI's
 *    `handle_callback_unexpected_error`, whose default is `panic!` — on the playback
 *    thread. Hence [guard] around every method, and a `release` that cannot throw at all.
 *
 * Audio focus is deliberately **not** here: see
 * [com.vanwaaij.dunlin.playback.AndroidPlaybackEnvironment], which owns it for the whole
 * app. This object knows about samples and nothing else.
 */
class AudioTrackSink internal constructor(
    private val newOutput: () -> PcmOutput,
    private val log: (String) -> Unit = {},
    private val nowNanos: () -> Long = System::nanoTime,
) : PcmSinkCallback {

    private val lock = Any()

    private var output: PcmOutput? = null
    private var format: PcmFormat? = null
    private var bufferBytes = 0
    private var prebufferFrames = 0L
    private var framesWritten = 0L
    private var started = false

    /** Reused across calls: one allocation per format, not one per buffer. */
    private var floats = FloatArray(0)
    private var shorts = ShortArray(0)

    override fun open(sampleRate: UInt, channels: UShort) = guard("open") {
        val rate = sampleRate.toInt()
        val channelCount = channels.toInt()
        if (rate <= 0 || channelCount <= 0) {
            throw SinkException.Device("the engine asked for ${rate} Hz / $channelCount channels")
        }
        synchronized(lock) {
            // The engine always releases before reopening at a new format, but `open` has
            // to be able to do it anyway: a sink that leaks an AudioTrack per track would
            // run a phone out of audio sessions in an album or two.
            releaseLocked()
            val out = newOutput()
            val chosen = negotiate(out, rate, channelCount)
            val bytes = AudioBuffering.bufferBytes(chosen.minBufferBytes, chosen.format)
            out.open(chosen.format, bytes)
            output = out
            format = chosen.format
            bufferBytes = bytes
            prebufferFrames = AudioBuffering.prebufferFrames(bytes, chosen.format)
            framesWritten = 0
            started = false
            AudioSinkReport.opened(chosen.format, bytes)
            log(
                "sink: open ${chosen.format.sampleRate} Hz ${chosen.format.channels} ch " +
                    "${chosen.format.encoding.label}, buffer $bytes B " +
                    "(${AudioBuffering.bufferMs(bytes, chosen.format)} ms)",
            )
        }
    }

    override fun write(samples: List<Float>): UInt = guard("write") {
        synchronized(lock) {
            val out = output ?: throw SinkException.Device("write before open")
            val current = format ?: throw SinkException.Device("write before open")
            if (samples.isEmpty()) return@synchronized 0u
            val offered = copyIn(samples, current)
            var accepted = 0
            val deadline = nowNanos() + WRITE_BUDGET_MS * NANOS_PER_MS
            val chunk = chunkSamples(current)
            // One AudioTrack.write per chunk, as many as fit the budget. Accepting most of
            // the offer in one call matters: the engine re-sends what was not accepted, and
            // UniFFI boxes every sample of it into a `List<Float>` again.
            while (accepted < offered) {
                val take = minOf(chunk, offered - accepted)
                val wrote = writeChunk(out, current, accepted, take)
                accepted += wrote
                if (wrote < take) break // the device is full: back-pressure, not a fault
                if (nowNanos() >= deadline) break
            }
            framesWritten += accepted / current.channels
            if (!started && framesWritten >= prebufferFrames) {
                out.start()
                started = true
            }
            AudioSinkReport.wrote(offered, accepted, out.underrunCount())
            accepted.toUInt()
        }
    }

    /**
     * Milliseconds of audio handed over but not yet audible.
     *
     * `getTimestamp` is the only honest answer and it is not always available (before the
     * track starts, and on some routes), so the fallback is "everything we have written
     * that a full buffer could still be holding". It never *throws*: the engine subtracts
     * this from the position it reports, and a thrown error there is absorbed as 0 ms and
     * counted as a sink failure, which would make a working sink look broken in
     * Diagnostics.
     */
    override fun latencyMs(): UInt = guard("latencyMs") {
        synchronized(lock) {
            val current = format ?: return@synchronized 0u
            val out = output ?: return@synchronized 0u
            val bufferMs = AudioBuffering.bufferMs(bufferBytes, current).toLong()
            val writtenMs = framesWritten * MS_PER_SECOND / current.sampleRate
            val played = try {
                out.playedFrames()
            } catch (error: Throwable) {
                AudioSinkReport.failed("getTimestamp: ${error.describe()}")
                null
            }
            val pending = played?.let { framesWritten - it }
            val ms = when {
                pending == null || pending < 0 -> minOf(bufferMs, writtenMs)
                else -> pending * MS_PER_SECOND / current.sampleRate
            }
            val clamped = ms.coerceIn(0, bufferMs * LATENCY_SANITY_FACTOR)
            AudioSinkReport.latency(clamped.toInt())
            clamped.toUInt()
        }
    }

    /**
     * Idempotent, and incapable of throwing. The engine may release a sink it never
     * opened, and it releases on every path including the error ones; a failure here is
     * recorded for Diagnostics and otherwise dropped, because there is nothing to retry
     * about a teardown.
     */
    override fun release() {
        synchronized(lock) { releaseLocked() }
    }

    // ---- internals ----

    private data class Negotiated(val format: PcmFormat, val minBufferBytes: Int)

    /**
     * Float first, 16-bit second. `getMinBufferSize` returning `ERROR_BAD_VALUE` (a
     * non-positive number) is how a device says "not this format", and asking it is far
     * cheaper than building a track to find out.
     */
    private fun negotiate(out: PcmOutput, rate: Int, channels: Int): Negotiated {
        val refused = mutableListOf<String>()
        PcmEncoding.entries.forEach { encoding ->
            val candidate = PcmFormat(rate, channels, encoding)
            val min = out.minBufferBytes(candidate)
            if (min > 0) {
                if (encoding != PcmEncoding.Float) {
                    log("sink: float PCM refused, falling back to ${encoding.label}")
                }
                return Negotiated(candidate, min)
            }
            refused += "${encoding.label} ($min)"
        }
        throw SinkException.NoDevice(
            "no PCM format this device accepts at $rate Hz / $channels ch: ${refused.joinToString()}",
        )
    }

    /** `List<Float>` into the reused array, converting to 16-bit when that is the format. */
    private fun copyIn(samples: List<Float>, current: PcmFormat): Int {
        val count = samples.size
        if (current.encoding == PcmEncoding.Float) {
            if (floats.size < count) floats = FloatArray(count)
            for (index in 0 until count) floats[index] = samples[index]
        } else {
            if (shorts.size < count) shorts = ShortArray(count)
            for (index in 0 until count) {
                shorts[index] = (samples[index].coerceIn(-1f, 1f) * PCM16_SCALE).roundToInt().toShort()
            }
        }
        return count
    }

    private fun writeChunk(out: PcmOutput, current: PcmFormat, offset: Int, count: Int): Int =
        if (current.encoding == PcmEncoding.Float) {
            out.writeFloats(floats.copyFrom(offset, count), count)
        } else {
            out.writeShorts(shorts.copyFrom(offset, count), count)
        }

    /**
     * Chunking keeps one blocking `AudioTrack.write` short. A whole offer in one call would
     * serve a pause up to a buffer late; [WRITE_CHUNK_MS] of audio bounds that, and the
     * loop in [write] still hands over the whole offer when the device is keeping up.
     */
    private fun chunkSamples(current: PcmFormat): Int =
        (current.sampleRate * WRITE_CHUNK_MS / MS_PER_SECOND).toInt().coerceAtLeast(1) *
            current.channels

    private fun releaseLocked() {
        val out = output ?: return
        output = null
        format = null
        started = false
        framesWritten = 0
        bufferBytes = 0
        try {
            out.pause()
            out.flush()
        } catch (error: Throwable) {
            AudioSinkReport.failed("stop: ${error.describe()}")
        }
        try {
            out.release()
        } catch (error: Throwable) {
            AudioSinkReport.failed("release: ${error.describe()}")
        }
    }

    /**
     * The one place a non-[SinkException] is stopped. Without it a `NullPointerException`
     * or an `IllegalStateException` from `AudioTrack` reaches UniFFI's unexpected-error
     * handler, which panics the engine's playback thread.
     */
    private inline fun <T> guard(operation: String, body: () -> T): T =
        try {
            body()
        } catch (error: SinkException) {
            AudioSinkReport.failed("$operation: ${error.message}")
            throw error
        } catch (error: Throwable) {
            val message = "$operation: ${error.describe()}"
            AudioSinkReport.failed(message)
            log("sink: $message")
            throw SinkException.Device(message)
        }

    private fun Throwable.describe(): String =
        "${this::class.java.simpleName}: ${message ?: "no message"}"

    /**
     * `AudioTrack.write` takes an offset, but [PcmOutput] takes a count so that a fake can
     * be written in five lines. A sub-array copy of one chunk is ~4 KiB; the alternative is
     * an offset parameter on an interface that exists to be small.
     */
    private fun FloatArray.copyFrom(offset: Int, count: Int): FloatArray =
        if (offset == 0 && count == size) this else copyOfRange(offset, offset + count)

    private fun ShortArray.copyFrom(offset: Int, count: Int): ShortArray =
        if (offset == 0 && count == size) this else copyOfRange(offset, offset + count)

    private companion object {
        const val MS_PER_SECOND = 1_000L
        const val NANOS_PER_MS = 1_000_000L

        /** One blocking `write` call's worth of audio. */
        const val WRITE_CHUNK_MS = 20L

        /** How long one `write` may spend handing chunks over before it must answer. */
        const val WRITE_BUDGET_MS = 40L

        /** 32767, not 32768: +1.0 would wrap to full-scale negative. */
        const val PCM16_SCALE = 32_767f

        /** A latency larger than two buffers is a wrong answer, not a slow device. */
        const val LATENCY_SANITY_FACTOR = 2L
    }
}
