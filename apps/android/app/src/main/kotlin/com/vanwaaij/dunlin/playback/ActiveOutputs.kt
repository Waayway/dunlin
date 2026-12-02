package com.vanwaaij.dunlin.playback

import android.media.AudioDeviceCallback
import android.media.AudioDeviceInfo
import android.media.AudioManager
import android.os.Build
import android.os.Handler
import android.os.Looper
import com.vanwaaij.dunlin.audio.ActiveOutputState
import com.vanwaaij.dunlin.audio.OutputRoutes
import com.vanwaaij.dunlin.audio.RouteDevice
import com.vanwaaij.dunlin.audio.RoutedOutput
import com.vanwaaij.dunlin.backend.Backend
import com.vanwaaij.dunlin.domain.OutputInfo

/**
 * Tells the core which output is playing, for as long as the media service lives.
 *
 * **Why it lives in the service and not on a screen.** The case the owner asked for is the
 * car: the phone is in a pocket, the screen is off and no activity exists. A route callback
 * registered by the equalizer screen would be gone by then, and the car would play the
 * phone's default curve. `PlaybackService` is the component that owns the session and
 * outlives the UI, so it is what owns this; the screen only *reads* the answer back out of
 * the core.
 *
 * Kotlin owns the knowledge, not Rust: only the platform can say "A2DP to VW Discover
 * Media". The core is told through the synchronous `Backend.setActiveOutput`, which is why
 * a callback can call it directly — it switches the live profile with no sink reopen (see
 * `docs/equalizer.md`, "Applying it live").
 */
class ActiveOutputs(
    private val audioManager: AudioManager?,
    private val backend: Backend,
    /** Where the screen reads the answer back from; see [ActiveOutputState]. */
    private val active: ActiveOutputState,
    private val log: (String) -> Unit = {},
    private val model: String? = Build.MODEL,
    /** Overridden in tests; in the app it is the playing `AudioTrack`'s own route. */
    private val routedDevice: () -> RouteDevice? = { RoutedOutput.current },
) {

    private var last: OutputInfo? = null

    private val callback = object : AudioDeviceCallback() {
        override fun onAudioDevicesAdded(addedDevices: Array<out AudioDeviceInfo>?) = refresh()

        override fun onAudioDevicesRemoved(removedDevices: Array<out AudioDeviceInfo>?) = refresh()
    }

    /**
     * Registers the callback and reports once straight away — "at startup and on each
     * change". The first report matters as much as the changes: the service is often
     * created *because* a car asked it to resume, i.e. with the route already switched.
     */
    fun start() {
        val manager = audioManager ?: return
        manager.registerAudioDeviceCallback(callback, Handler(Looper.getMainLooper()))
        RoutedOutput.onChange = { refresh() }
        refresh()
    }

    fun stop() {
        RoutedOutput.onChange = null
        audioManager?.unregisterAudioDeviceCallback(callback)
        // Deliberately *not* `setActiveOutput(null)`: the service stopping does not mean
        // the headphones were unplugged, and clearing the hint would drop the output's own
        // profile back to the default while the engine may still be finishing a buffer.
    }

    /**
     * Re-reads the route and pushes it, if it changed. Deduped because the platform fires
     * add/remove for input devices and for microphones too, and a write per event would
     * retune the engine for nothing.
     */
    fun refresh() {
        val chosen = OutputRoutes.choose(
            connected = connected(),
            routed = routedDevice(),
            model = model,
        )
        if (chosen == last) return
        last = chosen
        backend.setActiveOutput(chosen)
        active.report(chosen)
        log(
            "output: " + (chosen?.let { "${it.label} (${it.kind}) key=${it.key}" } ?: "not known"),
        )
    }

    private fun connected(): List<RouteDevice> =
        audioManager?.getDevices(AudioManager.GET_DEVICES_OUTPUTS)
            ?.map { RouteDevice(it.type, it.productName?.toString()) }
            .orEmpty()
}
