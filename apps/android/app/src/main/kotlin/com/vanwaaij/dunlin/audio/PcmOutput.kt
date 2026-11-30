package com.vanwaaij.dunlin.audio

/**
 * The platform's PCM output, as the three or four calls [AudioTrackSink] actually needs.
 *
 * It exists so that everything that can be got *wrong* — format negotiation, the buffer
 * size, chunking, the pre-buffer, latency arithmetic, error mapping, idempotent release —
 * is in [AudioTrackSink] and unit-tested on this host with [FakePcmOutput][fake], while
 * the `AudioTrack` calls themselves live in one small file ([AndroidPcmOutput]) that only
 * a phone can run.
 *
 * Every method may throw [uniffi.dunlin_ffi.SinkException] and nothing else; the sink
 * converts anything else it sees into one, because an exception that is not a
 * `SinkException` panics the engine's playback thread (see the phase 9g report, §4).
 */
internal interface PcmOutput {

    /**
     * The smallest buffer this device accepts for the format, in **bytes**, or a value
     * `<= 0` when the device refuses the format outright. `AudioTrack.getMinBufferSize`
     * answers exactly this, including its `ERROR_BAD_VALUE` for a format it cannot do,
     * which is what makes float-then-16-bit negotiation possible without constructing a
     * track first.
     */
    fun minBufferBytes(format: PcmFormat): Int

    /** Builds the track. [bufferBytes] is what [AudioBuffering] decided. */
    fun open(format: PcmFormat, bufferBytes: Int)

    /** `AudioTrack.play()`. Called once the pre-buffer is in, not in [open]. */
    fun start()

    /** Writes interleaved floats, returning the **samples** accepted (possibly 0). */
    fun writeFloats(samples: FloatArray, count: Int): Int

    /** Writes interleaved 16-bit samples, returning the samples accepted (possibly 0). */
    fun writeShorts(samples: ShortArray, count: Int): Int

    /**
     * Frames the device has actually played, from `AudioTrack.getTimestamp`, or `null`
     * when the device cannot say (it has not started, or the timestamp is unavailable on
     * this route — both are normal and neither is an error).
     */
    fun playedFrames(): Long?

    /** `AudioTrack.getUnderrunCount()`, cumulative for the life of this track. */
    fun underrunCount(): Int

    /** `AudioTrack.pause()`: stops consuming without discarding what is buffered. */
    fun pause()

    /** `AudioTrack.play()` after a [pause]. */
    fun resume()

    /** `AudioTrack.flush()`: throws away what is buffered. Only legal while paused. */
    fun flush()

    /** `AudioTrack.release()`. Must tolerate being called twice. */
    fun release()
}

/** What an output was asked to play: the three values `AudioTrack` is built from. */
internal data class PcmFormat(
    val sampleRate: Int,
    val channels: Int,
    val encoding: PcmEncoding,
) {
    val bytesPerFrame: Int get() = channels * encoding.bytesPerSample
}

/**
 * Float first, 16-bit as the documented fallback.
 *
 * The engine hands over `f32` samples, so `ENCODING_PCM_FLOAT` is a straight copy with no
 * conversion and no loss of headroom. Every phone with `minSdk 26` has it in the API
 * (API 21), but a particular output route can still refuse the format, and
 * `getMinBufferSize` is where that shows up. The fallback converts each sample with
 * `(s.coerceIn(-1f, 1f) * 32767).roundToInt()` — clamped, because the engine's limiter
 * keeps samples in range but a plugin chain or a loud master can still reach ±1.0 exactly,
 * and 32768 wraps to full-scale negative.
 */
internal enum class PcmEncoding(val bytesPerSample: Int, val label: String) {
    Float(4, "float"),
    Pcm16(2, "16-bit"),
}
