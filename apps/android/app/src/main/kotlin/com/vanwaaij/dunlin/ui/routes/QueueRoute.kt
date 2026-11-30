package com.vanwaaij.dunlin.ui.routes

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.vanwaaij.dunlin.domain.PlaySource
import com.vanwaaij.dunlin.ui.screens.PlayerViewModel
import com.vanwaaij.dunlin.ui.screens.QueueScreen

/** The queue page takes the queue slice only: the position never reaches this screen. */
@Composable
fun QueueRoute(player: PlayerViewModel, contentPadding: PaddingValues) {
    val queue by player.queue.collectAsStateWithLifecycle()
    QueueScreen(
        queue = queue,
        contentPadding = contentPadding,
        onPlayNow = { player.play(PlaySource.SingleTrack(it.track.id)) },
        onRemove = { player.removeFromQueue(it.entryId) },
        onToggleFavorite = { player.toggleFavorite(it.track.id, !it.track.isFavorite) },
    )
}
