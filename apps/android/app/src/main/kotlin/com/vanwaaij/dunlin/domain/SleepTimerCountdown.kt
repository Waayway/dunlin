package com.vanwaaij.dunlin.domain

/**
 * The pure half of the sleep timer: given the armed timer and how far playback has moved,
 * decide whether to stop and what to show. The ticking itself lives in the backend.
 */
object SleepTimerCountdown {

    /** Milliseconds left, or null when the timer is off or bound to the end of the track. */
    fun remainingMs(timer: SleepTimer, elapsedSinceArmedMs: Long): Long? = when (timer) {
        SleepTimer.Off -> null
        SleepTimer.EndOfTrack -> null
        is SleepTimer.After -> (timer.minutes * 60_000L - elapsedSinceArmedMs).coerceAtLeast(0)
    }

    /**
     * True when playback must stop now.
     *
     * [trackEnded] is what makes [SleepTimer.EndOfTrack] work: the backend passes true on
     * the tick where the position reached the track's duration.
     */
    fun shouldStop(timer: SleepTimer, elapsedSinceArmedMs: Long, trackEnded: Boolean): Boolean =
        when (timer) {
            SleepTimer.Off -> false
            SleepTimer.EndOfTrack -> trackEnded
            is SleepTimer.After -> elapsedSinceArmedMs >= timer.minutes * 60_000L
        }

    /** "28:04", or "End of track", or null when nothing is armed. */
    fun display(timer: SleepTimer, elapsedSinceArmedMs: Long): String? = when (timer) {
        SleepTimer.Off -> null
        SleepTimer.EndOfTrack -> timer.label
        is SleepTimer.After -> {
            val left = remainingMs(timer, elapsedSinceArmedMs) ?: 0
            val totalSeconds = (left + 999) / 1000
            "%d:%02d".format(totalSeconds / 60, totalSeconds % 60)
        }
    }
}
