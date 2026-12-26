package com.vanwaaij.dunlin.ui.routes

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import com.vanwaaij.dunlin.backend.BackendResult
import com.vanwaaij.dunlin.di.AppContainer
import com.vanwaaij.dunlin.domain.AiFilter
import com.vanwaaij.dunlin.domain.AlbumId
import com.vanwaaij.dunlin.domain.PlaySource
import com.vanwaaij.dunlin.domain.ShuffleMode
import com.vanwaaij.dunlin.domain.TrackSorting
import com.vanwaaij.dunlin.ui.ContainerViewModelFactory
import com.vanwaaij.dunlin.ui.components.SortSheet
import com.vanwaaij.dunlin.ui.screens.AlbumScreen
import com.vanwaaij.dunlin.ui.screens.AlbumViewModel
import com.vanwaaij.dunlin.ui.screens.PlayerViewModel
import com.vanwaaij.dunlin.ui.screens.TrackListEvents
import com.vanwaaij.dunlin.ui.trackmenu.LocalTrackMenu

@Composable
fun AlbumRoute(
    container: AppContainer,
    player: PlayerViewModel,
    albumId: String,
    contentPadding: PaddingValues,
) {
    val id = AlbumId(albumId)
    val viewModel: AlbumViewModel = viewModel(
        key = "album-$albumId",
        factory = ContainerViewModelFactory(container) { AlbumViewModel(it.backend, id) },
    )
    val state by viewModel.state.collectAsStateWithLifecycle()
    val sort by viewModel.sort.collectAsStateWithLifecycle()
    val settings by container.settings.state.collectAsStateWithLifecycle()
    val currentTrackId by player.currentTrackId.collectAsStateWithLifecycle()
    var sortOpen by remember { mutableStateOf(false) }
    val trackMenu = LocalTrackMenu.current

    // Remembered: the sort walks the whole list, and this ran on every recomposition of
    // the route -- which, while the route still collected the player state, meant twice a second.
    val tracks = remember(state, sort) {
        (state as? BackendResult.Ok)?.value?.let { viewModel.sortedTracks(it) }.orEmpty()
    }

    AlbumScreen(
        state = state,
        tracks = tracks,
        sort = sort,
        allowAi = settings.allowAiTracks,
        currentTrackId = currentTrackId,
        contentPadding = contentPadding,
        events = TrackListEvents(
            onPlayAll = { player.play(PlaySource.Album(id)) },
            onShuffleAll = {
                player.setShuffle(ShuffleMode.Tracks)
                player.play(PlaySource.Album(id))
            },
            onPlayTrack = { player.play(PlaySource.Album(id, startAt = it.id)) },
            onBlockedTrack = { player.report(AiFilter.BLOCKED_MESSAGE) },
            onOpenSort = { sortOpen = true },
            onRetry = viewModel::load,
            onOpenMenu = trackMenu::open,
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
