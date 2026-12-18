package com.vanwaaij.dunlin.audio

import java.util.concurrent.atomic.AtomicLong

/**
 * What the audio output has been asked to do, for Settings > Diagnostics.
 *
 * A process-wide object rather than a field on the sink, because the sink is created and
 * destroyed by the engine's playback thread and no screen has a handle on it. Counters,
 * a format and one error message: no PCM, no track id, nothing that says what is playing.
 *
 * Written from the playback thread, read from the main thread, so every field is either an
 * `AtomicLong` or `@Volatile` — the numbers do not have to agree with each other to be
 * useful, but a torn `long` would be a lie.
 */
object AudioSinkReport {

    private val opens = AtomicLong()
    private val writes = AtomicLong()
    private val shortWrites = AtomicLong()
    private val underruns = AtomicLong()

    @Volatile
    private var format: String = ""

    @Volatile
    private var bufferMs: Int = 0

    @Volatile
    private var latencyMs: Int = 0

    @Volatile
    private var lastError: String? = null

    internal fun opened(format: PcmFormat, bufferBytes: Int) {
        this.format = "${format.sampleRate} Hz, ${format.channels} ch, ${format.encoding.label}"
        this.bufferMs = AudioBuffering.bufferMs(bufferBytes, format)
        opens.incrementAndGet()
    }

    internal fun wrote(offered: Int, accepted: Int, underrunCount: Int) {
        writes.incrementAndGet()
        if (accepted < offered) shortWrites.incrementAndGet()
        // getUnderrunCount is cumulative per track, so the largest value seen is the
        // count for the current track; summing deltas across re-opens would be a second
        // piece of state for no extra truth.
        underruns.updateAndGet { maxOf(it, underrunCount.toLong()) }
    }

    internal fun latency(ms: Int) {
        latencyMs = ms
    }

    /** The message only; never the samples, the track or the URL that failed. */
    internal fun failed(message: String) {
        lastError = message.take(MAX_ERROR_CHARS)
    }

    /** The underrun count alone, for the combined network/audio buffering line. */
    fun underrunCount(): Long = underruns.get()

    /**
     * One line for the diagnostics block. Deliberately short: it is read in a chat
     * message from a phone nobody here can attach a debugger to.
     */
    fun describe(): String = if (opens.get() == 0L) {
        "no sink opened yet"
    } else {
        buildString {
            append(format)
            append(", buffer ").append(bufferMs).append(" ms")
            append(", latency ").append(latencyMs).append(" ms")
            append(", ").append(opens.get()).append(" open(s)")
            append(", ").append(writes.get()).append(" write(s)")
            append(", ").append(shortWrites.get()).append(" short")
            append(", ").append(underruns.get()).append(" underrun(s)")
            lastError?.let { append(", last error: ").append(it) }
        }
    }

    /** Visible for tests: the counters start again. Never called by the app. */
    internal fun reset() {
        opens.set(0)
        writes.set(0)
        shortWrites.set(0)
        underruns.set(0)
        format = ""
        bufferMs = 0
        latencyMs = 0
        lastError = null
    }

    /** A stack trace in a copyable diagnostics block is noise after the first line. */
    private const val MAX_ERROR_CHARS = 160
}
