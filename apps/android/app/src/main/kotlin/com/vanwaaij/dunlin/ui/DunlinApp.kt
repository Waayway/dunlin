@file:OptIn(androidx.compose.material3.ExperimentalMaterial3Api::class)

package com.vanwaaij.dunlin.ui

import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.QueueMusic
import androidx.compose.material3.Icon
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationRail
import androidx.compose.material3.NavigationRailItem
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.navigation.NavGraph.Companion.findStartDestination
import androidx.navigation.compose.currentBackStackEntryAsState
import androidx.navigation.compose.rememberNavController
import com.vanwaaij.dunlin.backend.BackendChoice
import com.vanwaaij.dunlin.backend.rust.CoreStatus
import com.vanwaaij.dunlin.di.AppContainer
import com.vanwaaij.dunlin.perf.FrameStatsOverlay
import com.vanwaaij.dunlin.perf.JankMonitor
import com.vanwaaij.dunlin.perf.rememberFrameStats
import com.vanwaaij.dunlin.perf.showDeveloperTools
import com.vanwaaij.dunlin.ui.components.DunlinSnackbarHost
import com.vanwaaij.dunlin.ui.components.MiniPlayer
import com.vanwaaij.dunlin.ui.components.PlayerActions
import com.vanwaaij.dunlin.ui.components.PlayerBar
import com.vanwaaij.dunlin.ui.components.PressableIconButton
import com.vanwaaij.dunlin.ui.components.QueueButton
import com.vanwaaij.dunlin.ui.components.SleepTimerSheet
import com.vanwaaij.dunlin.ui.feedback.ActionFeedbackHost
import com.vanwaaij.dunlin.ui.login.CheckingSplash
import com.vanwaaij.dunlin.ui.login.LoginUiState
import com.vanwaaij.dunlin.ui.login.LoginViewModel
import com.vanwaaij.dunlin.ui.nav.DunlinNavHost
import com.vanwaaij.dunlin.ui.player.LocalIsPlaying
import com.vanwaaij.dunlin.ui.player.miniPlayerDrag
import com.vanwaaij.dunlin.ui.nav.Routes
import com.vanwaaij.dunlin.ui.nav.TopLevelDestination
import com.vanwaaij.dunlin.ui.nav.WidthClass
import com.vanwaaij.dunlin.ui.routes.LoginRoute
import com.vanwaaij.dunlin.ui.screens.PlayerViewModel
import com.vanwaaij.dunlin.ui.trackmenu.LocalTrackMenu
import com.vanwaaij.dunlin.ui.trackmenu.TrackMenuController
import com.vanwaaij.dunlin.ui.trackmenu.TrackMenuSheet
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map

/**
 * The shell: navigation (bottom bar on compact width, rail on medium and expanded), the
 * player surface (mini player above the bottom bar, desktop-style two-row player bar when
 * there is a rail), the sleep timer sheet and the one snackbar.
 *
 * Now Playing is fullscreen: it hides the player surface and the top bar, because it *is*
 * the player.
 */
@Composable
fun DunlinApp(container: AppContainer, modifier: Modifier = Modifier) {
    // The session gate, and the only one: this ViewModel is created here, routed on here,
    // and handed to Settings for the account row. No screen decides for itself whether the
    // app is signed in, and because it is Activity-scoped the polling job and the whole
    // flow survive a rotation.
    val login: LoginViewModel = viewModel(
        factory = ContainerViewModelFactory(container) { deps ->
            LoginViewModel(
                backend = deps.backend,
                // Signing out must not leave 9d's listening state behind for the next
                // account to resume into.
                onSignedOut = { deps.car.controller.clearStoredSession() },
            )
        },
    )
    val loginState by login.state.collectAsStateWithLifecycle()
    // The real core is built on a background thread, so the gate's "checking" state covers
    // its start-up too; a failure is shown on the sign-in screen, because with no core
    // there is nothing to sign in to.
    val coreStatus by container.coreStatus.collectAsStateWithLifecycle()

    when (loginState) {
        is LoginUiState.Checking -> CheckingSplash(modifier)
        is LoginUiState.LoggedIn -> SignedInShell(container, login, modifier)
        else -> LoginRoute(
            viewModel = login,
            modifier = modifier,
            coreFailure = (coreStatus as? CoreStatus.Failed)?.message,
            onUseDemoData = if (showDeveloperTools) {
                { container.settings.setBackendChoice(BackendChoice.Fake) }
            } else {
                null
            },
        )
    }
}

/** The shell proper: everything that needs a session. */
@Composable
private fun SignedInShell(
    container: AppContainer,
    login: LoginViewModel,
    modifier: Modifier = Modifier,
) {
    val navController = rememberNavController()
    val player: PlayerViewModel = viewModel(
        factory = ContainerViewModelFactory(container) { PlayerViewModel(it.backend, it.feedback) },
    )
    val transport by player.transport.collectAsStateWithLifecycle()
    // Collected but deliberately NOT read here: the shell hands the State down as a lambda,
    // so a position tick invalidates the seek bar and the progress line, not the Scaffold.
    val position = player.position.collectAsStateWithLifecycle()
    // Also collected without being read here, and provided below as `LocalIsPlaying`.
    val isPlaying = player.isPlaying.collectAsStateWithLifecycle()
    val snackbar = remember { SnackbarHostState() }
    var sleepOpen by remember { mutableStateOf(false) }
    val menuScope = rememberCoroutineScope()
    val trackMenu = remember(container) { TrackMenuController(container.backend, menuScope) }

    // Only the frame-stats switch, narrowed: a theme or quality change must not drag the
    // whole shell through a recomposition, and neither must the twice-a-second jank line
    // (which is why `overlayLine` is written here but read only inside the overlay).
    val frameStats = rememberFrameStats()
    val overlayLine = remember { mutableStateOf("") }
    val showFrameStats by remember(container) {
        container.settings.state.map { it.showFrameStats }.distinctUntilChanged()
    }.collectAsStateWithLifecycle(initialValue = container.settings.current.showFrameStats)

    // Everything a refused action has to say goes through here: one collector, one host,
    // de-duplicated and logged under `DunlinAction` (phase 9k).
    ActionFeedbackHost(container.feedback, snackbar)

    // The favourite ids, once per session, as early as there is a session to load them
    // for: until this lands every heart in the app is drawn as unknown rather than empty.
    // Idempotent and shared with the container's library probe, so it is one request.
    LaunchedEffect(container.favorites) { container.favorites.ensureLoaded() }

    val backStackEntry by navController.currentBackStackEntryAsState()
    val route = backStackEntry?.destination?.route
    val fullscreen = route == Routes.NOW_PLAYING

    // Remembered: a fresh bundle of method references on every recomposition is a fresh
    // argument for every player surface below.
    val actions = remember(player) {
        PlayerActions(
            onPlayPause = player::playPause,
            onNext = player::next,
            onPrevious = player::previous,
            onSeek = player::seek,
            onCycleShuffle = player::cycleShuffle,
            onCycleRepeat = player::cycleRepeat,
            onOpenSleepTimer = { sleepOpen = true },
        )
    }

    JankMonitor(
        route = route,
        enabled = showFrameStats,
        stats = frameStats,
        overlayLine = overlayLine,
    )

    BoxWithConstraints(modifier.fillMaxSize()) {
        val widthClass = WidthClass.of(maxWidth)
        CompositionLocalProvider(
            LocalSnackbar provides snackbar,
            LocalFavorites provides container.favorites,
            LocalTrackMenu provides trackMenu,
            // A State, not a Boolean: the equalizer bars on the playing row read it in
            // their own leaf, so starting playback recomposes three bars and not the shell.
            LocalIsPlaying provides isPlaying,
        ) {
            // The first play is where the notification permission is asked for, and this is
            // where the app already knows playback started.
            NotificationPermissionGate(settings = container.settings, isPlaying = transport.isPlaying)
            Row(Modifier.fillMaxSize()) {
                if (!widthClass.usesBottomBar && !fullscreen) {
                    NavRail(
                        currentRoute = route,
                        onNavigate = { navController.navigateTopLevel(it) },
                        onOpenQueue = { navController.navigate(Routes.QUEUE) },
                    )
                }
                Scaffold(
                    modifier = Modifier.fillMaxSize(),
                    snackbarHost = { DunlinSnackbarHost(snackbar) },
                    topBar = {
                        if (!fullscreen) {
                            TopAppBar(
                                title = { Text(titleFor(route)) },
                                navigationIcon = {
                                    // Every page the bottom bar/rail does not switch
                                    // between is a drill-down (D-24): queue, settings'
                                    // own sub-pages, album, artist, playlist.
                                    if (route != null && route !in Routes.topLevel) {
                                        PressableIconButton(onClick = { navController.popBackStack() }) {
                                            Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "Back")
                                        }
                                    }
                                },
                                actions = {
                                    // The queue is collected *here*, inside the actions
                                    // slot, so the badge's count changing invalidates one
                                    // button and not the shell around it.
                                    val queue by player.queue.collectAsStateWithLifecycle()
                                    QueueButton(
                                        count = queue.userQueue.size + queue.contextQueue.size,
                                        onClick = { navController.navigate(Routes.QUEUE) },
                                    )
                                },
                            )
                        }
                    },
                    bottomBar = {
                        if (!fullscreen) {
                            Column {
                            if (widthClass.usesBottomBar) {
                                MiniPlayer(
                                    transport = transport,
                                    progress = { position.value.fraction },
                                    onOpen = { navController.navigate(Routes.NOW_PLAYING) },
                                    onPlayPause = player::playPause,
                                    onNext = player::next,
                                    // Drag the strip up to open Now Playing; tapping it
                                    // still does the same thing.
                                    rowModifier = Modifier.miniPlayerDrag {
                                        navController.navigate(Routes.NOW_PLAYING)
                                    },
                                )
                                BottomBar(
                                    currentRoute = route,
                                    onNavigate = { navController.navigateTopLevel(it) },
                                )
                            } else {
                                PlayerBar(
                                    transport = transport,
                                    position = { position.value },
                                    actions = actions,
                                    onOpen = { navController.navigate(Routes.NOW_PLAYING) },
                                )
                            }
                            }
                        }
                    },
                ) { padding ->
                    DunlinNavHost(
                        navController = navController,
                        container = container,
                        player = player,
                        login = login,
                        contentPadding = PaddingValues(),
                        modifier = Modifier.fillMaxSize().padding(padding),
                    )
                }
            }
        }
        FrameStatsOverlay(overlayLine, Modifier.align(Alignment.TopEnd))
    }

    if (sleepOpen) {
        SleepTimerSheet(
            current = transport.sleepTimer,
            countdown = null,
            onSelect = {
                player.setSleepTimer(it)
                sleepOpen = false
            },
            onDismiss = { sleepOpen = false },
        )
    }

    // D-21: the one track-overflow sheet, rendered here because this is where both the
    // nav controller (for "Go to album"/"Go to artist") and the player (for "Play
    // next"/"Add to queue") are in scope — a route only has to call `trackMenu.open`.
    trackMenu.target?.let { track ->
        TrackMenuSheet(
            track = track,
            playlists = trackMenu.playlists,
            onDismiss = trackMenu::dismiss,
            onPlayNext = {
                player.playNext(listOf(track.id))
                trackMenu.dismiss()
            },
            onAddToQueue = {
                player.enqueue(listOf(track.id))
                trackMenu.dismiss()
            },
            onOpenPlaylistPicker = trackMenu::loadPlaylists,
            onAddToPlaylist = { playlistId ->
                player.addToPlaylist(playlistId, track.id)
                trackMenu.dismiss()
            },
            onGoToAlbum = {
                navController.navigate(Routes.album(track.albumId.value))
                trackMenu.dismiss()
            },
            onGoToArtist = {
                navController.navigate(Routes.artist(track.artistId.value))
                trackMenu.dismiss()
            },
        )
    }
}

@Composable
private fun BottomBar(currentRoute: String?, onNavigate: (TopLevelDestination) -> Unit) {
    NavigationBar {
        TopLevelDestination.entries.forEach { destination ->
            NavigationBarItem(
                selected = currentRoute == destination.route,
                onClick = { onNavigate(destination) },
                icon = { Icon(destination.icon, contentDescription = destination.label) },
                label = { Text(destination.label) },
            )
        }
    }
}

@Composable
private fun NavRail(
    currentRoute: String?,
    onNavigate: (TopLevelDestination) -> Unit,
    onOpenQueue: () -> Unit,
) {
    NavigationRail {
        TopLevelDestination.entries.forEach { destination ->
            NavigationRailItem(
                selected = currentRoute == destination.route,
                onClick = { onNavigate(destination) },
                icon = { Icon(destination.icon, contentDescription = destination.label) },
                label = { Text(destination.label) },
            )
        }
        NavigationRailItem(
            selected = currentRoute == Routes.QUEUE,
            onClick = onOpenQueue,
            icon = { Icon(Icons.Filled.QueueMusic, contentDescription = "Queue") },
            label = { Text("Queue") },
        )
    }
}

private fun androidx.navigation.NavHostController.navigateTopLevel(destination: TopLevelDestination) {
    navigate(destination.route) {
        popUpTo(graph.findStartDestination().id) { saveState = true }
        launchSingleTop = true
        restoreState = true
    }
}

internal fun titleFor(route: String?): String = when {
    route == null -> "Dunlin"
    route == Routes.QUEUE -> "Queue"
    route == Routes.EQUALIZER -> "Equalizer"
    route == Routes.CAR_SETTINGS -> "Android Auto and car"
    route.startsWith("album") -> "Album"
    route.startsWith("artist") -> "Artist"
    route.startsWith("playlist") -> "Playlist"
    else -> TopLevelDestination.entries.firstOrNull { it.route == route }?.label ?: "Dunlin"
}
