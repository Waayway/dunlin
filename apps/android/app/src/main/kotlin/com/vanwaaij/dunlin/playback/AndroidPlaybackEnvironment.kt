package com.vanwaaij.dunlin.playback

import android.content.Context
import android.media.AudioAttributes
import android.media.AudioFocusRequest
import android.media.AudioManager
import com.vanwaaij.dunlin.car.CarLog

/**
 * Audio focus and call state over [AudioManager], plus the focus listener that pauses,
 * ducks and comes back. The decisions themselves are [FocusPolicy]'s; this class only
 * talks to the framework and applies them through the callbacks it is given.
 *
 * `AUDIOFOCUS_GAIN` with `USAGE_MEDIA` / `CONTENT_TYPE_MUSIC` is what a music app is
 * supposed to ask for, and `setWillPauseWhenDucked(false)` says we duck ourselves rather
 * than letting the framework pause us.
 */
class AndroidPlaybackEnvironment(
    context: Context,
    private val log: CarLog = CarLog.None,
    private val isPlaying: () -> Boolean,
    private val onPause: () -> Unit,
    private val onResume: () -> Unit,
    private val onDuck: (Boolean) -> Unit,
) : PlaybackEnvironment {

    private val audioManager = context.getSystemService(AudioManager::class.java)

    private var pausedForTransientLoss = false
    private var held = false

    private val listener = AudioManager.OnAudioFocusChangeListener { change ->
        when (val action = FocusPolicy.actionFor(change, isPlaying(), pausedForTransientLoss)) {
            is FocusAction.Pause -> {
                pausedForTransientLoss = action.resumeWhenRegained
                log.log("audio focus: lost (transient=${action.resumeWhenRegained}), pausing")
                onPause()
            }

            FocusAction.Duck -> {
                log.log("audio focus: ducking")
                onDuck(true)
            }

            is FocusAction.Regain -> {
                onDuck(false)
                if (action.resume) {
                    log.log("audio focus: regained, resuming")
                    pausedForTransientLoss = false
                    onResume()
                }
            }

            FocusAction.Nothing -> Unit
        }
    }

    private val request: AudioFocusRequest =
        AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
            .setAudioAttributes(
                AudioAttributes.Builder()
                    .setUsage(AudioAttributes.USAGE_MEDIA)
                    .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
                    .build(),
            )
            .setWillPauseWhenDucked(false)
            .setOnAudioFocusChangeListener(listener)
            .build()

    override fun requestAudioFocus(): Boolean {
        val manager = audioManager ?: return true
        val result = manager.requestAudioFocus(request)
        held = result == AudioManager.AUDIOFOCUS_REQUEST_GRANTED
        if (!held) log.log("audio focus: request refused ($result)")
        return held
    }

    override fun abandonAudioFocus() {
        if (!held) return
        audioManager?.abandonAudioFocusRequest(request)
        held = false
        pausedForTransientLoss = false
    }

    override fun isInCall(): Boolean {
        val mode = audioManager?.mode ?: return false
        return mode == AudioManager.MODE_IN_CALL || mode == AudioManager.MODE_IN_COMMUNICATION
    }

    /** True when the active output is a car's own audio bus (Automotive OS, not projection). */
    fun outputIsAutomotiveBus(): Boolean {
        val devices = audioManager?.getDevices(AudioManager.GET_DEVICES_OUTPUTS) ?: return false
        return devices.any { it.type == android.media.AudioDeviceInfo.TYPE_BUS }
    }
}
