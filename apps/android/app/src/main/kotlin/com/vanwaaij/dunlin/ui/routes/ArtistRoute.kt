package com.vanwaaij.dunlin.ui.routes

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.navigation.NavHostController
import com.vanwaaij.dunlin.di.AppContainer
import com.vanwaaij.dunlin.domain.AiFilter
import com.vanwaaij.dunlin.domain.ArtistId
import com.vanwaaij.dunlin.domain.PlaySource
import com.vanwaaij.dunlin.domain.ShuffleMode
import com.vanwaaij.dunlin.ui.ContainerViewModelFactory
import com.vanwaaij.dunlin.ui.nav.Routes
import com.vanwaaij.dunlin.ui.screens.ArtistScreen
import com.vanwaaij.dunlin.ui.screens.ArtistViewModel
import com.vanwaaij.dunlin.ui.screens.PlayerViewModel
import com.vanwaaij.dunlin.ui.screens.TrackListEvents
import com.vanwaaij.dunlin.ui.trackmenu.LocalTrackMenu

@Composable
fun ArtistRoute(
    container: AppContainer,
    player: PlayerViewModel,
    navController: NavHostController,
    artistId: String,
    contentPadding: PaddingValues,
) {
    val id = ArtistId(artistId)
    val viewModel: ArtistViewModel = viewModel(
        key = "artist-$artistId",
        factory = ContainerViewModelFactory(container) { ArtistViewModel(it.backend, id) },
    )
    val state by viewModel.state.collectAsStateWithLifecycle()
    val settings by container.settings.state.collectAsStateWithLifecycle()
    val currentTrackId by player.currentTrackId.collectAsStateWithLifecycle()
    val trackMenu = LocalTrackMenu.current

    ArtistScreen(
        state = state,
        allowAi = settings.allowAiTracks,
        currentTrackId = currentTrackId,
        contentPadding = contentPadding,
        onAlbumClick = { navController.navigate(Routes.album(it)) },
        events = TrackListEvents(
            onPlayAll = { player.play(PlaySource.ArtistTopTracks(id)) },
            onShuffleAll = {
                player.setShuffle(ShuffleMode.Tracks)
                player.play(PlaySource.ArtistTopTracks(id))
            },
            onPlayTrack = { player.play(PlaySource.ArtistTopTracks(id, startAt = it.id)) },
            onBlockedTrack = { player.report(AiFilter.BLOCKED_MESSAGE) },
            onOpenSort = {},
            onRetry = viewModel::load,
            onOpenMenu = trackMenu::open,
        ),
    )
}
