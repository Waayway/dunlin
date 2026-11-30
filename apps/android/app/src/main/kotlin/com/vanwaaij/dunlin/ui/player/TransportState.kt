package com.vanwaaij.dunlin.ui.player

import androidx.compose.runtime.Immutable
import com.vanwaaij.dunlin.domain.PlaybackStatus
import com.vanwaaij.dunlin.domain.PlayerState
import com.vanwaaij.dunlin.domain.RepeatMode
import com.vanwaaij.dunlin.domain.ShuffleMode
import com.vanwaaij.dunlin.domain.SleepTimer
import com.vanwaaij.dunlin.domain.Track

/**
 * What a player surface needs to draw its buttons and its track line — and deliberately
 * **not** the playback position.
 *
 * The backend pushes a whole new [PlayerState] every tick (500 ms with the fake player, and
 * far more often with a real one), and the only field that changed is the position. A
 * composable that takes the whole snapshot therefore recomposes twice a second even though
 * nothing it draws has changed. This slice changes only when the track, the status or one of
 * the modes changes, so `distinctUntilChanged` stops the tick at the ViewModel.
 *
 * The position is in [PlaybackPosition] and is read inside the seek bar and the time
 * labels, nowhere else.
 */
@Immutable
data class TransportState(
    val current: Track? = null,
    val status: PlaybackStatus = PlaybackStatus.Idle,
    val shuffle: ShuffleMode = ShuffleMode.Off,
    val repeat: RepeatMode = RepeatMode.Off,
    val sleepTimer: SleepTimer = SleepTimer.Off,
) {
    val isPlaying: Boolean get() = status == PlaybackStatus.Playing

    val durationMs: Long get() = current?.durationMs ?: 0

    companion object {
        fun of(state: PlayerState): TransportState = TransportState(
            current = state.current,
            status = state.status,
            shuffle = state.shuffle,
            repeat = state.repeat,
            sleepTimer = state.sleepTimer,
        )
    }
}
