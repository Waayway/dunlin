package com.vanwaaij.dunlin.ui.routes

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.navigation.NavHostController
import com.vanwaaij.dunlin.backend.BackendResult
import com.vanwaaij.dunlin.di.AppContainer
import com.vanwaaij.dunlin.domain.AiFilter
import com.vanwaaij.dunlin.domain.PlaySource
import com.vanwaaij.dunlin.domain.ShuffleMode
import com.vanwaaij.dunlin.domain.TrackSorting
import com.vanwaaij.dunlin.ui.ContainerViewModelFactory
import com.vanwaaij.dunlin.ui.components.SortSheet
import com.vanwaaij.dunlin.ui.nav.Routes
import com.vanwaaij.dunlin.ui.screens.CollectionScreen
import com.vanwaaij.dunlin.ui.screens.CollectionViewModel
import com.vanwaaij.dunlin.ui.screens.PlayerViewModel
import com.vanwaaij.dunlin.ui.screens.TrackListEvents

@Composable
fun CollectionRoute(
    container: AppContainer,
    player: PlayerViewModel,
    navController: NavHostController,
    contentPadding: PaddingValues,
) {
    val viewModel: CollectionViewModel = viewModel(
        factory = ContainerViewModelFactory(container) { CollectionViewModel(it.backend) },
    )
    val state by viewModel.state.collectAsStateWithLifecycle()
    val sort by viewModel.sort.collectAsStateWithLifecycle()
    val settings by container.settings.state.collectAsStateWithLifecycle()
    val currentTrackId by player.currentTrackId.collectAsStateWithLifecycle()
    var sortOpen by remember { mutableStateOf(false) }

    // Remembered: see AlbumRoute -- sorting and the id list both ran on every recomposition.
    val favorites = remember(state, sort) {
        (state as? BackendResult.Ok)?.value?.let { viewModel.sortedFavorites(it) }.orEmpty()
    }
    val favoriteIds = remember(favorites) { favorites.map { it.id } }

    CollectionScreen(
        state = state,
        favorites = favorites,
        sort = sort,
        allowAi = settings.allowAiTracks,
        currentTrackId = currentTrackId,
        contentPadding = contentPadding,
        onAlbumClick = { navController.navigate(Routes.album(it)) },
        onArtistClick = { navController.navigate(Routes.artist(it)) },
        onPlaylistClick = { navController.navigate(Routes.playlist(it)) },
        events = TrackListEvents(
            onPlayAll = { player.play(PlaySource.Tracks(favoriteIds, "Favorites")) },
            onShuffleAll = {
                player.setShuffle(ShuffleMode.Tracks)
                player.play(PlaySource.Tracks(favoriteIds, "Favorites"))
            },
            onPlayTrack = { player.play(PlaySource.Tracks(favoriteIds, "Favorites", startAt = it.id)) },
            onBlockedTrack = { player.report(AiFilter.BLOCKED_MESSAGE) },
            onToggleFavorite = { viewModel.toggleFavorite(it.id, !it.isFavorite) },
            onOpenSort = { sortOpen = true },
            onRetry = viewModel::load,
        ),
    )

    if (sortOpen) {
        SortSheet(
            current = sort,
            keys = TrackSorting.keysFor(hasManualOrder = false),
            onSelect = {
                viewModel.setSort(it)
                sortOpen = false
            },
            onDismiss = { sortOpen = false },
        )
    }
}
