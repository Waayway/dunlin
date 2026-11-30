package com.vanwaaij.dunlin.playback

import android.media.AudioManager

/** What an audio-focus change should do to playback. */
sealed interface FocusAction {

    /** Pause now. [resumeWhenRegained] marks a transient loss (a navigation prompt, a call). */
    data class Pause(val resumeWhenRegained: Boolean) : FocusAction

    /** Keep playing quietly: a short system sound wants to be heard over the music. */
    data object Duck : FocusAction

    /** Focus is back: undo the duck and resume if we paused for a transient loss. */
    data class Regain(val resume: Boolean) : FocusAction

    data object Nothing : FocusAction
}

/**
 * Audio focus, decided as a pure function of the change and what we were doing. Pure
 * because this is the part that goes wrong silently: "music never came back after the
 * navigation prompt" is a state-machine bug, and a state machine is testable.
 *
 * | change | playing? | action |
 * |---|---|---|
 * | `AUDIOFOCUS_LOSS` | yes | Pause, do not come back (another app took over for good) |
 * | `AUDIOFOCUS_LOSS_TRANSIENT` | yes | Pause, come back when focus returns |
 * | `AUDIOFOCUS_LOSS_TRANSIENT_CAN_DUCK` | yes | Duck |
 * | `AUDIOFOCUS_GAIN` | — | Regain, resuming only if the loss was transient |
 */
object FocusPolicy {

    fun actionFor(change: Int, isPlaying: Boolean, pausedForTransientLoss: Boolean): FocusAction =
        when (change) {
            AudioManager.AUDIOFOCUS_LOSS ->
                if (isPlaying) FocusAction.Pause(resumeWhenRegained = false) else FocusAction.Nothing

            AudioManager.AUDIOFOCUS_LOSS_TRANSIENT ->
                if (isPlaying) FocusAction.Pause(resumeWhenRegained = true) else FocusAction.Nothing

            AudioManager.AUDIOFOCUS_LOSS_TRANSIENT_CAN_DUCK ->
                if (isPlaying) FocusAction.Duck else FocusAction.Nothing

            AudioManager.AUDIOFOCUS_GAIN -> FocusAction.Regain(resume = pausedForTransientLoss)

            else -> FocusAction.Nothing
        }

    /** How far down a duck goes, as a fraction of the current volume position. */
    const val DUCK_FACTOR = 0.2f
}
