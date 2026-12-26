package com.vanwaaij.dunlin.audio

import android.media.AudioAttributes
import android.media.AudioDeviceInfo
import android.media.AudioFormat
import android.media.AudioRouting
import android.media.AudioTimestamp
import android.media.AudioTrack
import android.os.Handler
import android.os.Looper
import uniffi.dunlin_ffi.SinkException

/**
 * The real `AudioTrack`, and nothing else: no negotiation, no arithmetic, no state machine
 * beyond "is there a track". Everything that can be reasoned about is in [AudioTrackSink],
 * which is unit-tested; this file is the part only the owner's phone can run.
 *
 * The choices worth defending:
 *
 * - **`MODE_STREAM`**, because the engine produces audio as it decodes. `MODE_STATIC` is
 *   for a sound you have in full before you start.
 * - **`AudioAttributes(USAGE_MEDIA, CONTENT_TYPE_MUSIC)`**, which is what makes the system
 *   treat this as music: the media volume slider, ducking against a navigation prompt, and
 *   the right routing to a car head unit. Its `AudioFocusRequest` twin lives in
 *   [com.vanwaaij.dunlin.playback.AndroidPlaybackEnvironment]; the attributes must match,
 *   and they do.
 * - **`PERFORMANCE_MODE_NONE`**, not `LOW_LATENCY`. Low latency buys a smaller buffer at
 *   the cost of more wake-ups and a higher underrun risk, which is the trade a game or a
 *   synth wants and exactly the wrong one for music: nobody hears 100 ms between tapping
 *   play and the first note, and everybody hears a dropout. `POWER_SAVING` would be
 *   tempting for battery, but it allows the framework to add latency we then have to
 *   subtract in [AudioTrackSink.latencyMs], so the honest middle is NONE.
 * - **`WRITE_BLOCKING`**, because blocking *is* the back-pressure the engine's sink
 *   contract asks for (phase 9g, §4). [AudioTrackSink] keeps each call to ~20 ms of audio
 *   so a blocking write never delays a pause or a seek by more than that.
 */
internal class AndroidPcmOutput : PcmOutput {

    private var track: AudioTrack? = null
    private var routing: AudioRouting.OnRoutingChangedListener? = null
    private val timestamp = AudioTimestamp()

    override fun minBufferBytes(format: PcmFormat): Int {
        return when (val mask = ChannelMask.forChannelCount(format.channels)) {
            is ChannelMask.Positional ->
                AudioTrack.getMinBufferSize(format.sampleRate, mask.mask, encoding(format))

            is ChannelMask.Index -> {
                // getMinBufferSize has no index-mask overload: ask it for stereo's minimum
                // frame count instead and scale by this format's own frame size.
                val stereo = AudioTrack.getMinBufferSize(
                    format.sampleRate,
                    AudioFormat.CHANNEL_OUT_STEREO,
                    encoding(format),
                )
                if (stereo <= 0) return stereo
                val stereoBytesPerFrame = 2 * format.encoding.bytesPerSample
                (stereo / stereoBytesPerFrame) * format.bytesPerFrame
            }
        }
    }

    override fun open(format: PcmFormat, bufferBytes: Int) {
        val built = try {
            AudioTrack.Builder()
                .setAudioAttributes(
                    AudioAttributes.Builder()
                        .setUsage(AudioAttributes.USAGE_MEDIA)
                        .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
                        .build(),
                )
                .setAudioFormat(
                    AudioFormat.Builder()
                        .setEncoding(encoding(format))
                        .setSampleRate(format.sampleRate)
                        .apply {
                            when (val mask = ChannelMask.forChannelCount(format.channels)) {
                                is ChannelMask.Positional -> setChannelMask(mask.mask)
                                is ChannelMask.Index -> setChannelIndexMask(mask.mask)
                            }
                        }
                        .build(),
                )
                .setBufferSizeInBytes(bufferBytes)
                .setTransferMode(AudioTrack.MODE_STREAM)
                .setPerformanceMode(AudioTrack.PERFORMANCE_MODE_NONE)
                .build()
        } catch (error: Throwable) {
            throw SinkException.NoDevice("AudioTrack could not be built: ${error.text()}")
        }
        if (built.state != AudioTrack.STATE_INITIALIZED) {
            built.release()
            throw SinkException.NoDevice("AudioTrack came up in state ${built.state}")
        }
        track = built
        watchRouting(built)
    }

    override fun start() {
        val current = track ?: throw SinkException.Device("start before open")
        try {
            current.play()
        } catch (error: IllegalStateException) {
            throw SinkException.Device("AudioTrack.play failed: ${error.text()}")
        }
    }

    override fun writeFloats(samples: FloatArray, count: Int): Int =
        checked(track?.write(samples, 0, count, AudioTrack.WRITE_BLOCKING))

    override fun writeShorts(samples: ShortArray, count: Int): Int =
        checked(track?.write(samples, 0, count, AudioTrack.WRITE_BLOCKING))

    override fun playedFrames(): Long? {
        val current = track ?: return null
        if (!current.getTimestamp(timestamp)) return null
        return timestamp.framePosition
    }

    override fun underrunCount(): Int = track?.underrunCount ?: 0

    override fun pause() {
        track?.pause()
    }

    override fun resume() {
        track?.play()
    }

    override fun flush() {
        track?.flush()
    }

    override fun release() {
        track?.let { current ->
            routing?.let { current.removeOnRoutingChangedListener(it) }
            current.release()
        }
        routing = null
        track = null
        RoutedOutput.changed(null)
    }

    /**
     * Publishes the device this track is really going to, now and on every change
     * (`AudioRouting.OnRoutingChangedListener`), so the equalizer follows the *actual*
     * route rather than the best guess from the connected-device list. See [RoutedOutput].
     *
     * The listener runs on the main looper (`Handler(null)` would need a looper this thread
     * has not got — the engine calls `open` from its own worker), which is also where
     * `ActiveOutputs` wants to be told.
     */
    private fun watchRouting(current: AudioTrack) {
        RoutedOutput.changed(current.routedDevice?.asRouteDevice())
        val listener = AudioRouting.OnRoutingChangedListener { routed ->
            RoutedOutput.changed((routed as? AudioTrack)?.routedDevice?.asRouteDevice())
        }
        routing = listener
        current.addOnRoutingChangedListener(listener, Handler(Looper.getMainLooper()))
    }

    private fun AudioDeviceInfo.asRouteDevice() = RouteDevice(type, productName?.toString())

    /**
     * `AudioTrack.write` answers with either a count or a negative error code, and the two
     * that matter are told apart: `ERROR_DEAD_OBJECT` means the output is gone (the engine
     * should stop), anything else means this call was refused.
     */
    private fun checked(result: Int?): Int = when {
        result == null -> throw SinkException.Device("write before open")
        result >= 0 -> result
        result == AudioTrack.ERROR_DEAD_OBJECT ->
            throw SinkException.NoDevice("the audio output went away (ERROR_DEAD_OBJECT)")

        else -> throw SinkException.Device("AudioTrack.write returned $result")
    }

    private fun encoding(format: PcmFormat) = when (format.encoding) {
        PcmEncoding.Float -> AudioFormat.ENCODING_PCM_FLOAT
        PcmEncoding.Pcm16 -> AudioFormat.ENCODING_PCM_16BIT
    }

    private fun Throwable.text() = "${this::class.java.simpleName}: ${message ?: "no message"}"

    companion object {
        /**
         * The sink the app installs, with the platform output behind it. One per process:
         * the core takes it in its constructor and the engine opens and releases it as
         * tracks come and go.
         */
        fun sink(log: (String) -> Unit = {}): AudioTrackSink =
            AudioTrackSink(newOutput = { AndroidPcmOutput() }, log = log)
    }
}
