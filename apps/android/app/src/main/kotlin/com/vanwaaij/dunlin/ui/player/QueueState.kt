package com.vanwaaij.dunlin.ui.player

import androidx.compose.runtime.Immutable
import com.vanwaaij.dunlin.domain.PlayerState
import com.vanwaaij.dunlin.domain.QueueItem
import com.vanwaaij.dunlin.domain.Track

/**
 * The queue page's slice: what is playing, what the user queued, what the context plays
 * next. No position, so a 60-row queue does not re-measure its rows twice a second.
 */
@Immutable
data class QueueState(
    val current: Track? = null,
    val userQueue: List<QueueItem> = emptyList(),
    val contextQueue: List<QueueItem> = emptyList(),
    val contextLabel: String = "",
) {
    val isEmpty: Boolean get() = current == null && userQueue.isEmpty() && contextQueue.isEmpty()

    companion object {
        fun of(state: PlayerState): QueueState = QueueState(
            current = state.current,
            userQueue = state.userQueue,
            contextQueue = state.contextQueue,
            contextLabel = state.contextLabel,
        )
    }
}
