package com.vanwaaij.dunlin.audio

/**
 * The buffer size and the pre-buffer, as arithmetic rather than as a constant.
 *
 * Both numbers are a compromise and the compromise is worth writing down:
 *
 * - **too small** and the track underruns on every scheduler hiccup, which is audible as a
 *   click or a stutter and shows up in `AudioTrack.getUnderrunCount()`;
 * - **too large** and a seek lags, because *nothing flushes the sink on a seek* — the
 *   engine leaves whatever the output has already buffered to play out (phase 9g, §4), so
 *   the buffer is the floor on how long after a seek the new audio is heard.
 *
 * So: at least twice the device's own minimum (one buffer being played while the next is
 * written — the usual factor, and `getMinBufferSize` is already a lower bound rather than
 * a comfortable size), and then clamped into [MIN_MS]…[MAX_MS] of audio.
 */
internal object AudioBuffering {

    /** Below this a hiccup is audible; above [MAX_MS] a seek is audibly late. */
    const val MIN_MS = 120

    const val MAX_MS = 320

    /** How much of the buffer is filled before `AudioTrack.play()` is called. */
    const val PREBUFFER_MS = 60

    /** `getMinBufferSize` is a floor, not a working size; one spare buffer is the norm. */
    private const val MIN_FACTOR = 2

    fun bufferBytes(minBufferBytes: Int, format: PcmFormat): Int {
        val floor = bytesFor(MIN_MS, format)
        val ceiling = bytesFor(MAX_MS, format)
        val doubled = minBufferBytes * MIN_FACTOR
        // The device's own minimum wins over our ceiling: a buffer smaller than the
        // minimum is not a smaller buffer, it is a track that refuses to be built.
        return doubled.coerceIn(floor, ceiling).coerceAtLeast(minBufferBytes)
    }

    /** Frames of audio to hand over before starting playback. */
    fun prebufferFrames(bufferBytes: Int, format: PcmFormat): Long {
        val prebuffer = bytesFor(PREBUFFER_MS, format).coerceAtMost(bufferBytes)
        return (prebuffer / format.bytesPerFrame).toLong()
    }

    /** How many ms of audio a full buffer holds — the latency fallback, and a log line. */
    fun bufferMs(bufferBytes: Int, format: PcmFormat): Int {
        if (format.sampleRate <= 0) return 0
        val frames = bufferBytes / format.bytesPerFrame
        return (frames * MS_PER_SECOND / format.sampleRate)
    }

    private fun bytesFor(ms: Int, format: PcmFormat): Int =
        (format.sampleRate.toLong() * ms / MS_PER_SECOND).toInt() * format.bytesPerFrame

    private const val MS_PER_SECOND = 1_000
}
