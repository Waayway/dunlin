package com.vanwaaij.dunlin.domain

import androidx.compose.runtime.Immutable

/** What the transport is doing. */
enum class PlaybackStatus { Idle, Playing, Paused, Buffering }

/**
 * The whole player snapshot the UI renders. One immutable value, pushed as a Flow, so the
 * mini player, the player bar and Now Playing can never disagree.
 */
@Immutable
data class PlayerState(
    val status: PlaybackStatus = PlaybackStatus.Idle,
    val current: Track? = null,
    val positionMs: Long = 0,
    /**
     * The *transport's* duration, which is the right one for a stream: the core sends it
     * as a field (`PlayerSnapshot.duration_ms`) rather than letting a shell read it off
     * the track's catalogue metadata, which can disagree with what is actually playing.
     */
    val durationMs: Long = 0,
    val shuffle: ShuffleMode = ShuffleMode.Off,
    val repeat: RepeatMode = RepeatMode.Off,
    /**
     * F-24. `1.0` is the recording's own tempo. Live state, not a persisted setting —
     * every fresh launch starts here, same as the desktop's speed menu.
     */
    val speed: Float = 1.0f,
    /** 0..1; the desktop calls this the volume position because the curve is not linear. */
    val volumePosition: Float = 0.7f,
    val sleepTimer: SleepTimer = SleepTimer.Off,
    /**
     * Seconds left on the armed timer. The core owns the clock, so the countdown label
     * reads this instead of subtracting an "armed at" time in the UI;
     * [SleepTimerCountdown] stays in use for the fake backend, which has no core clock.
     */
    val sleepRemainingSecs: Long? = null,
    /** User-queued items, played before the context continues. */
    val userQueue: List<QueueItem> = emptyList(),
    /** The rest of the album/playlist/radio that is playing. */
    val contextQueue: List<QueueItem> = emptyList(),
    val contextLabel: String = "",
    /**
     * What the user asked for, kept so the resume store can write down *where* the queue
     * came from and "last album or playlist from its beginning" has an id to use
     * (`resume.ResumeSnapshot`). Null when nothing was ever played in this session.
     */
    val contextSource: PlaySource? = null,
    /**
     * A transport, resolver or engine failure that happened *between* calls, so there is
     * no `BackendResult` to carry it. The player bar shows it; it is not a failed call.
     */
    val error: String? = null,
) {
    val isPlaying: Boolean get() = status == PlaybackStatus.Playing
}
