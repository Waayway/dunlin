package com.vanwaaij.dunlin.playback

/**
 * Keeps audio focus in sync with [SessionNeed], for every playback start and not just the
 * resume path: requests focus on the transition into [SessionNeed.Playing] (pausing if it
 * is refused, since nothing else will), and abandons it once the session goes to
 * [SessionNeed.Nothing]. [SessionNeed.Holding] (paused mid-queue) keeps whatever focus state
 * it had, matching the service's own wake-lock and controller rules for that need.
 *
 * Edge-triggered on [onNeed] so a focus grant already held is not re-requested on every
 * player-state tick while playback continues.
 */
class AudioFocusGate(
    private val environment: PlaybackEnvironment,
    private val pause: () -> Unit,
) {

    private var lastNeed: SessionNeed? = null

    fun onNeed(need: SessionNeed) {
        if (need == lastNeed) return
        lastNeed = need
        when (need) {
            SessionNeed.Playing -> if (!environment.requestAudioFocus()) pause()
            SessionNeed.Nothing -> environment.abandonAudioFocus()
            SessionNeed.Holding -> Unit
        }
    }
}
