package com.vanwaaij.dunlin.ui.routes

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.navigation.NavHostController
import com.vanwaaij.dunlin.di.AppContainer
import com.vanwaaij.dunlin.ui.ContainerViewModelFactory
import com.vanwaaij.dunlin.ui.nav.Routes
import com.vanwaaij.dunlin.ui.screens.HomeScreen
import com.vanwaaij.dunlin.ui.screens.HomeViewModel

@Composable
fun HomeRoute(
    container: AppContainer,
    navController: NavHostController,
    contentPadding: PaddingValues,
) {
    val viewModel: HomeViewModel = viewModel(
        factory = ContainerViewModelFactory(container) { HomeViewModel(it.backend) },
    )
    val state by viewModel.state.collectAsStateWithLifecycle()
    val refreshing by viewModel.refreshing.collectAsStateWithLifecycle()

    // Reloads every time Home becomes the visible page, not just the first time the
    // ViewModel is created -- the nav graph keeps it alive across tab switches (D-8), so
    // without this a newly played track would never show up on Home until a restart.
    LaunchedEffect(Unit) { viewModel.load(silently = true) }

    HomeScreen(
        state = state,
        onAlbumClick = { navController.navigate(Routes.album(it)) },
        onPlaylistClick = { navController.navigate(Routes.playlist(it)) },
        onArtistClick = { navController.navigate(Routes.artist(it)) },
        onRetry = { viewModel.load() },
        isRefreshing = refreshing,
        onRefresh = { viewModel.load(silently = true) },
        contentPadding = contentPadding,
    )
}
