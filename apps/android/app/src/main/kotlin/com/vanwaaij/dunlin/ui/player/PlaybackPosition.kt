package com.vanwaaij.dunlin.ui.player

import androidx.compose.runtime.Immutable
import com.vanwaaij.dunlin.domain.PlayerState

/**
 * The position and the duration, the one slice that really does change on every tick.
 *
 * It is always passed as a `() -> PlaybackPosition` lambda over a `State`, never read in a
 * screen-level composable: a deferred read puts the invalidation in the composable that
 * calls the lambda — the seek bar, the time labels, the thin progress line — and leaves
 * everything above it alone.
 */
@Immutable
data class PlaybackPosition(
    val positionMs: Long = 0,
    val durationMs: Long = 0,
) {
    /** 0..1 along the track; 0 when there is no duration to divide by. */
    val fraction: Float
        get() = if (durationMs <= 0) 0f else (positionMs.toFloat() / durationMs).coerceIn(0f, 1f)

    companion object {
        fun of(state: PlayerState): PlaybackPosition =
            PlaybackPosition(positionMs = state.positionMs, durationMs = state.durationMs)
    }
}
