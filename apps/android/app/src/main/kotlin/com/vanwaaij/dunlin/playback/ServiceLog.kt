package com.vanwaaij.dunlin.playback

import android.util.Log

/**
 * One logcat tag for the life of the media session service, and one vocabulary for *why*
 * playback stopped.
 *
 * The owner's complaint this phase answers is "it stops a few seconds after I switch apps",
 * and the thing that makes such a report actionable is a single line naming the cause. So
 * every way playback can end has a [StopReason] and every one of them is logged with the
 * same prefix: one `adb logcat -s DunlinService` and the answer is on screen.
 */
object ServiceLog {

    /** `adb logcat -s DunlinService`. */
    const val TAG: String = "DunlinService"

    fun info(message: String) {
        Log.i(TAG, message)
    }

    fun warn(message: String, error: Throwable? = null) {
        if (error == null) Log.w(TAG, message) else Log.w(TAG, message, error)
    }

    /** `stopped: <reason>` — the line to grep for when music ended and nobody asked it to. */
    fun stopped(reason: StopReason, detail: String? = null) {
        val suffix = detail?.takeIf { it.isNotBlank() }?.let { ": $it" } ?: ""
        Log.i(TAG, "stopped: ${reason.description}$suffix")
    }
}

/**
 * Every way playback can stop, in the owner's words rather than the framework's.
 *
 * The list is closed on purpose: a stop that is not one of these is a stop nobody wrote
 * down, which is the state this phase started from.
 */
enum class StopReason(val description: String) {
    /** Another app took audio focus for good (a call, another player). */
    AudioFocusLost("audio focus lost to another app"),

    /** Headphones or Bluetooth went away (`ACTION_AUDIO_BECOMING_NOISY`). */
    OutputDisconnected("the audio output was disconnected"),

    /** The Rust core or the sink reported a failure. */
    CoreError("the player reported an error"),

    /** The user pressed pause, here or on the notification, the lock screen or in the car. */
    UserPaused("paused by the user"),

    /** The idle rule in `PlaybackService.watchForIdle` fired. */
    IdleTimeout("idle with nothing queued"),

    /** `Service.onDestroy` — the system, or our own idle stop. */
    ServiceDestroyed("the media service was destroyed"),

    /** The queue ran out. */
    QueueFinished("the queue finished"),
}
