package com.vanwaaij.dunlin.ui.routes

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.navigation.NavHostController
import com.vanwaaij.dunlin.di.AppContainer
import com.vanwaaij.dunlin.domain.AiFilter
import com.vanwaaij.dunlin.domain.PlaySource
import com.vanwaaij.dunlin.ui.ContainerViewModelFactory
import com.vanwaaij.dunlin.ui.nav.Routes
import com.vanwaaij.dunlin.ui.screens.PlayerViewModel
import com.vanwaaij.dunlin.ui.screens.SearchEvents
import com.vanwaaij.dunlin.ui.screens.SearchScreen
import com.vanwaaij.dunlin.ui.screens.SearchViewModel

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

    SearchScreen(
        query = query,
        state = state,
        allowAi = settings.allowAiTracks,
        currentTrackId = currentTrackId,
        contentPadding = contentPadding,
        events = SearchEvents(
            onQueryChange = viewModel::onQueryChange,
            onPlayTrack = { player.play(PlaySource.SingleTrack(it.id)) },
            onBlockedTrack = { player.report(AiFilter.BLOCKED_MESSAGE) },
            onToggleFavorite = { player.toggleFavorite(it.id, !it.isFavorite) },
            onAlbumClick = { navController.navigate(Routes.album(it)) },
            onArtistClick = { navController.navigate(Routes.artist(it)) },
            onPlaylistClick = { navController.navigate(Routes.playlist(it)) },
            onRetry = viewModel::search,
        ),
    )
}
