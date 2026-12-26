package com.vanwaaij.dunlin.ui.routes

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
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
import com.vanwaaij.dunlin.domain.ShuffleMode
import com.vanwaaij.dunlin.domain.TrackSorting
import com.vanwaaij.dunlin.ui.ContainerViewModelFactory
import com.vanwaaij.dunlin.ui.components.SortSheet
import com.vanwaaij.dunlin.ui.screens.HistoryScreen
import com.vanwaaij.dunlin.ui.screens.HistoryViewModel
import com.vanwaaij.dunlin.ui.screens.PlayerViewModel
import com.vanwaaij.dunlin.ui.screens.TrackListEvents
import com.vanwaaij.dunlin.ui.trackmenu.LocalTrackMenu

@Composable
fun HistoryRoute(
    container: AppContainer,
    player: PlayerViewModel,
    contentPadding: PaddingValues,
) {
    val viewModel: HistoryViewModel = viewModel(
        factory = ContainerViewModelFactory(container) { HistoryViewModel(it.backend) },
    )
    val state by viewModel.state.collectAsStateWithLifecycle()
    val sort by viewModel.sort.collectAsStateWithLifecycle()
    val refreshing by viewModel.refreshing.collectAsStateWithLifecycle()
    val settings by container.settings.state.collectAsStateWithLifecycle()
    val currentTrackId by player.currentTrackId.collectAsStateWithLifecycle()
    var sortOpen by remember { mutableStateOf(false) }
    val trackMenu = LocalTrackMenu.current

    // Reloads every time History becomes the visible page, not just the first time the
    // ViewModel is created -- the nav graph keeps it alive across tab switches (D-8), so
    // without this a track played just now would never show up here until a restart.
    LaunchedEffect(Unit) { viewModel.load(silently = true) }

    // Remembered: the sort walks the whole list, and this ran on every recomposition of
    // the route -- which, while the route still collected the player state, meant twice a second.
    val entries = remember(state, sort) {
        (state as? BackendResult.Ok)?.value?.let { viewModel.sortedEntries(it) }.orEmpty()
    }
    val ids = remember(entries) { entries.map { it.track.id } }

    HistoryScreen(
        state = state,
        entries = entries,
        sort = sort,
        allowAi = settings.allowAiTracks,
        currentTrackId = currentTrackId,
        playedAgo = viewModel::playedAgo,
        isRefreshing = refreshing,
        onRefresh = { viewModel.load(silently = true) },
        contentPadding = contentPadding,
        events = TrackListEvents(
            onPlayAll = { player.play(PlaySource.Tracks(ids, "History")) },
            onShuffleAll = {
                player.setShuffle(ShuffleMode.Tracks)
                player.play(PlaySource.Tracks(ids, "History"))
            },
            onPlayTrack = { player.play(PlaySource.Tracks(ids, "History", startAt = it.id)) },
            onBlockedTrack = { player.report(AiFilter.BLOCKED_MESSAGE) },
            onOpenSort = { sortOpen = true },
            onRetry = { viewModel.load() },
            onOpenMenu = trackMenu::open,
        ),
    )

    if (sortOpen) {
        SortSheet(
            current = sort,
            keys = TrackSorting.keysFor(hasManualOrder = false, hasPlayHistory = true),
            onSelect = {
                viewModel.setSort(it)
                sortOpen = false
            },
            onDismiss = { sortOpen = false },
        )
    }
}
