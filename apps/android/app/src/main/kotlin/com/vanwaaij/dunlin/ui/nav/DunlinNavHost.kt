package com.vanwaaij.dunlin.ui.nav

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.navigation.NavHostController
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import com.vanwaaij.dunlin.di.AppContainer
import com.vanwaaij.dunlin.ui.login.LoginViewModel
import com.vanwaaij.dunlin.ui.motion.dunlinEnter
import com.vanwaaij.dunlin.ui.motion.dunlinExit
import com.vanwaaij.dunlin.ui.motion.dunlinPopEnter
import com.vanwaaij.dunlin.ui.motion.dunlinPopExit
import com.vanwaaij.dunlin.ui.routes.AlbumRoute
import com.vanwaaij.dunlin.ui.routes.ArtistRoute
import com.vanwaaij.dunlin.ui.routes.CarSettingsRoute
import com.vanwaaij.dunlin.ui.routes.CollectionRoute
import com.vanwaaij.dunlin.ui.routes.EqualizerRoute
import com.vanwaaij.dunlin.ui.routes.HistoryRoute
import com.vanwaaij.dunlin.ui.routes.HomeRoute
import com.vanwaaij.dunlin.ui.routes.NowPlayingRoute
import com.vanwaaij.dunlin.ui.routes.PlaylistRoute
import com.vanwaaij.dunlin.ui.routes.QueueRoute
import com.vanwaaij.dunlin.ui.routes.SearchRoute
import com.vanwaaij.dunlin.ui.routes.SettingsRoute
import com.vanwaaij.dunlin.ui.screens.PlayerViewModel

/**
 * Every destination in one place. Each entry is a thin `*Route` that builds the screen's
 * ViewModel from [container] and hands the screen a state object plus callbacks — the
 * screens themselves know nothing about navigation or the backend.
 *
 * The four transition lambdas are passed explicitly: left out, `NavHost` falls back to
 * Navigation Compose's own default, which is a 700 ms cross-fade in both directions. See
 * `ui/motion/NavTransitions.kt`.
 */
@Composable
fun DunlinNavHost(
    navController: NavHostController,
    container: AppContainer,
    player: PlayerViewModel,
    /** The shell's session gate; Settings > Account signs out through it. */
    login: LoginViewModel,
    widthClass: WidthClass,
    contentPadding: PaddingValues,
    modifier: Modifier = Modifier,
) {
    NavHost(
        navController = navController,
        startDestination = Routes.HOME,
        modifier = modifier,
        enterTransition = { dunlinEnter() },
        exitTransition = { dunlinExit() },
        popEnterTransition = { dunlinPopEnter() },
        popExitTransition = { dunlinPopExit() },
    ) {
        composable(Routes.HOME) {
            HomeRoute(container, navController, contentPadding)
        }
        composable(Routes.SEARCH) {
            SearchRoute(container, player, navController, contentPadding)
        }
        composable(Routes.COLLECTION) {
            CollectionRoute(container, player, navController, contentPadding)
        }
        composable(Routes.HISTORY) {
            HistoryRoute(container, player, contentPadding)
        }
        composable(Routes.SETTINGS) {
            SettingsRoute(container, login, navController, contentPadding)
        }
        composable(Routes.CAR_SETTINGS) {
            CarSettingsRoute(container, contentPadding)
        }
        composable(Routes.EQUALIZER) {
            EqualizerRoute(container, contentPadding)
        }
        composable(Routes.QUEUE) {
            QueueRoute(player, contentPadding)
        }
        composable(Routes.NOW_PLAYING) {
            NowPlayingRoute(
                container = container,
                player = player,
                widthClass = widthClass,
                onBack = { navController.popBackStack() },
                onOpenEqualizer = { navController.navigate(Routes.EQUALIZER) },
            )
        }
        composable(Routes.ALBUM) { entry ->
            AlbumRoute(
                container = container,
                player = player,
                albumId = entry.arguments?.getString(Routes.ARG_ID).orEmpty(),
                contentPadding = contentPadding,
            )
        }
        composable(Routes.ARTIST) { entry ->
            ArtistRoute(
                container = container,
                player = player,
                navController = navController,
                artistId = entry.arguments?.getString(Routes.ARG_ID).orEmpty(),
                contentPadding = contentPadding,
            )
        }
        composable(Routes.PLAYLIST) { entry ->
            PlaylistRoute(
                container = container,
                player = player,
                playlistId = entry.arguments?.getString(Routes.ARG_ID).orEmpty(),
                contentPadding = contentPadding,
            )
        }
    }
}
