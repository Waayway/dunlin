package com.vanwaaij.dunlin.ui.routes

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.navigation.NavHostController
import com.vanwaaij.dunlin.backend.valueOrNull
import com.vanwaaij.dunlin.di.AppContainer
import com.vanwaaij.dunlin.domain.AiFilter
import com.vanwaaij.dunlin.domain.PlaySource
import com.vanwaaij.dunlin.ui.ContainerViewModelFactory
import com.vanwaaij.dunlin.ui.nav.Routes
import com.vanwaaij.dunlin.ui.screens.PlayerViewModel
import com.vanwaaij.dunlin.ui.screens.SearchEvents
import com.vanwaaij.dunlin.ui.screens.SearchScreen
import com.vanwaaij.dunlin.ui.screens.SearchViewModel
import com.vanwaaij.dunlin.ui.trackmenu.LocalTrackMenu

@Composable
fun SearchRoute(
    container: AppContainer,
    player: PlayerViewModel,
    navController: NavHostController,
    contentPadding: PaddingValues,
) {
    val viewModel: SearchViewModel = viewModel(
        factory = ContainerViewModelFactory(container) { SearchViewModel(it.backend) },
    )
    val query by viewModel.query.collectAsStateWithLifecycle()
    val state by viewModel.state.collectAsStateWithLifecycle()
    val settings by container.settings.state.collectAsStateWithLifecycle()
    val currentTrackId by player.currentTrackId.collectAsStateWithLifecycle()
    val trackMenu = LocalTrackMenu.current

    SearchScreen(
        query = query,
        state = state,
        allowAi = settings.allowAiTracks,
        currentTrackId = currentTrackId,
        contentPadding = contentPadding,
        events = SearchEvents(
            onQueryChange = viewModel::onQueryChange,
            onPlayTrack = { track ->
                // Queues every result, as the desktop does, so skip/next walks the rest of
                // the search results rather than stopping after one track (owner answer).
                val tracks = state.valueOrNull()?.tracks ?: listOf(track)
                player.play(
                    PlaySource.Tracks(
                        ids = tracks.map { it.id },
                        label = "Search results",
                        startAt = track.id,
                    ),
                )
            },
            onBlockedTrack = { player.report(AiFilter.BLOCKED_MESSAGE) },
            onAlbumClick = { navController.navigate(Routes.album(it)) },
            onArtistClick = { navController.navigate(Routes.artist(it)) },
            onPlaylistClick = { navController.navigate(Routes.playlist(it)) },
            onRetry = viewModel::search,
            onOpenMenu = trackMenu::open,
        ),
    )
}
