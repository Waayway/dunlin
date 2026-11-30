package com.vanwaaij.dunlin.audio

import uniffi.dunlin_ffi.SinkException

/**
 * A [PcmOutput] that behaves like an `AudioTrack` without being one: it refuses formats,
 * accepts part of a write, reports underruns, claims a playback position and throws where
 * `AudioTrack` throws.
 *
 * This is the whole reason [AudioTrackSink] takes an interface. The real output needs a
 * phone; the negotiation, the buffer arithmetic, the chunking, the pre-buffer, the latency
 * fallback and the error mapping are all exercised here.
 */
internal class FakePcmOutput(
    /** Encodings `getMinBufferSize` answers for; anything else gets `ERROR_BAD_VALUE`. */
    private val supports: Set<PcmEncoding> = setOf(PcmEncoding.Float, PcmEncoding.Pcm16),
    private val minBufferBytes: Int = 4_096,
    /** Samples one write call will take, as `AudioTrack` would when its buffer is full. */
    var acceptPerWrite: Int = Int.MAX_VALUE,
) : PcmOutput {

    val floatsWritten = mutableListOf<Float>()
    val shortsWritten = mutableListOf<Short>()

    var opens = 0
        private set
    var starts = 0
        private set
    var pauses = 0
        private set
    var flushes = 0
        private set
    var releases = 0
        private set
    var writeCalls = 0
        private set

    var openedFormat: PcmFormat? = null
        private set
    var openedBytes = 0
        private set

    /** What [playedFrames] answers; `null` is "the device cannot say", which is normal. */
    var played: Long? = null

    var underruns = 0

    /** Set to throw from the named operation, the way a released track does. */
    var throwFrom: String? = null

    private var open = false

    override fun minBufferBytes(format: PcmFormat): Int =
        if (format.encoding in supports) minBufferBytes else ERROR_BAD_VALUE

    override fun open(format: PcmFormat, bufferBytes: Int) {
        maybeThrow("open")
        opens += 1
        open = true
        openedFormat = format
        openedBytes = bufferBytes
    }

    override fun start() {
        maybeThrow("start")
        starts += 1
    }

    override fun writeFloats(samples: FloatArray, count: Int): Int {
        maybeThrow("write")
        writeCalls += 1
        val accepted = minOf(count, acceptPerWrite)
        for (index in 0 until accepted) floatsWritten += samples[index]
        return accepted
    }

    override fun writeShorts(samples: ShortArray, count: Int): Int {
        maybeThrow("write")
        writeCalls += 1
        val accepted = minOf(count, acceptPerWrite)
        for (index in 0 until accepted) shortsWritten += samples[index]
        return accepted
    }

    override fun playedFrames(): Long? {
        maybeThrow("timestamp")
        return played
    }

    override fun underrunCount(): Int = underruns

    override fun pause() {
        maybeThrow("pause")
        pauses += 1
    }

    override fun resume() {
        maybeThrow("resume")
    }

    override fun flush() {
        maybeThrow("flush")
        flushes += 1
    }

    override fun release() {
        maybeThrow("release")
        releases += 1
        open = false
    }

    val isOpen: Boolean get() = open

    private fun maybeThrow(operation: String) {
        if (throwFrom != operation) return
        // Not a SinkException: the point is that AudioTrack throws IllegalStateException,
        // and that such a throw must never reach the native caller.
        throw IllegalStateException("AudioTrack is in an unexpected state ($operation)")
    }

    private companion object {
        /** `AudioTrack.ERROR_BAD_VALUE`, which is what a refused format answers. */
        const val ERROR_BAD_VALUE = -2
    }
}

/** The `SinkException` a test expects, with its message, in one line. */
internal fun SinkException.describe(): String = "${this::class.java.simpleName}: $message"
