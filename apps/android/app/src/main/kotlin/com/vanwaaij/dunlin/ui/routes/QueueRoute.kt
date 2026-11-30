package com.vanwaaij.dunlin.ui.routes

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.vanwaaij.dunlin.domain.PlaySource
import com.vanwaaij.dunlin.ui.screens.PlayerViewModel
import com.vanwaaij.dunlin.ui.screens.QueueScreen

@Composable
fun QueueRoute(player: PlayerViewModel, contentPadding: PaddingValues) {
    val state by player.state.collectAsStateWithLifecycle()
    QueueScreen(
        state = state,
        contentPadding = contentPadding,
        onPlayNow = { player.play(PlaySource.SingleTrack(it.track.id)) },
        onRemove = { player.removeFromQueue(it.entryId) },
        onToggleFavorite = { player.toggleFavorite(it.track.id, !it.track.isFavorite) },
    )
}
