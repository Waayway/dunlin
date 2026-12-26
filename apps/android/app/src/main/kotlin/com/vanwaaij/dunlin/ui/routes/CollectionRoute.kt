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
import com.vanwaaij.dunlin.ui.trackmenu.LocalTrackMenu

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
    val tab by viewModel.tab.collectAsStateWithLifecycle()
    val refreshing by viewModel.refreshing.collectAsStateWithLifecycle()
    val settings by container.settings.state.collectAsStateWithLifecycle()
    val currentTrackId by player.currentTrackId.collectAsStateWithLifecycle()
    var sortOpen by remember { mutableStateOf(false) }
    val trackMenu = LocalTrackMenu.current

    // Reloads every time Collection becomes the visible page, not just the first time the
    // ViewModel is created -- the nav graph keeps it alive across tab switches (D-8), so
    // without this a like or a new album added elsewhere would never show up here.
    LaunchedEffect(Unit) { viewModel.load(silently = true) }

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
        tab = tab,
        onTabChange = viewModel::setTab,
        isRefreshing = refreshing,
        onRefresh = { viewModel.load(silently = true) },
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
            onOpenSort = { sortOpen = true },
            onRetry = { viewModel.load() },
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
