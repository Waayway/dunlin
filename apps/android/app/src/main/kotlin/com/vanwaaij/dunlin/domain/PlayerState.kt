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
    val shuffle: ShuffleMode = ShuffleMode.Off,
    val repeat: RepeatMode = RepeatMode.Off,
    /** 0..1; the desktop calls this the volume position because the curve is not linear. */
    val volumePosition: Float = 0.7f,
    val sleepTimer: SleepTimer = SleepTimer.Off,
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
) {
    val durationMs: Long get() = current?.durationMs ?: 0
    val isPlaying: Boolean get() = status == PlaybackStatus.Playing
}
