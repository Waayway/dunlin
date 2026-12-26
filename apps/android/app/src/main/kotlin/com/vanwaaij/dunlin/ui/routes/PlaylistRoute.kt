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
import com.vanwaaij.dunlin.domain.PlaySource
import com.vanwaaij.dunlin.domain.PlaylistId
import com.vanwaaij.dunlin.domain.ShuffleMode
import com.vanwaaij.dunlin.domain.TrackSorting
import com.vanwaaij.dunlin.ui.ContainerViewModelFactory
import com.vanwaaij.dunlin.ui.components.SortSheet
import com.vanwaaij.dunlin.ui.screens.PlayerViewModel
import com.vanwaaij.dunlin.ui.screens.PlaylistScreen
import com.vanwaaij.dunlin.ui.screens.PlaylistViewModel
import com.vanwaaij.dunlin.ui.screens.TrackListEvents
import com.vanwaaij.dunlin.ui.trackmenu.LocalTrackMenu

@Composable
fun PlaylistRoute(
    container: AppContainer,
    player: PlayerViewModel,
    playlistId: String,
    contentPadding: PaddingValues,
) {
    val id = PlaylistId(playlistId)
    val viewModel: PlaylistViewModel = viewModel(
        key = "playlist-$playlistId",
        factory = ContainerViewModelFactory(container) { PlaylistViewModel(it.backend, id) },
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

    PlaylistScreen(
        state = state,
        tracks = tracks,
        sort = sort,
        allowAi = settings.allowAiTracks,
        currentTrackId = currentTrackId,
        contentPadding = contentPadding,
        events = TrackListEvents(
            onPlayAll = { player.play(PlaySource.Playlist(id)) },
            onShuffleAll = {
                player.setShuffle(ShuffleMode.Tracks)
                player.play(PlaySource.Playlist(id))
            },
            onPlayTrack = { player.play(PlaySource.Playlist(id, startAt = it.id)) },
            onBlockedTrack = { player.report(AiFilter.BLOCKED_MESSAGE) },
            onOpenSort = { sortOpen = true },
            onRetry = viewModel::load,
            onOpenMenu = trackMenu::open,
        ),
    )

    if (sortOpen) {
        SortSheet(
            current = sort,
            // A playlist is the one list with a manual order, so it keeps "Playlist order".
            keys = TrackSorting.keysFor(hasManualOrder = true),
            onSelect = {
                viewModel.setSort(it)
                sortOpen = false
            },
            onDismiss = { sortOpen = false },
        )
    }
}
