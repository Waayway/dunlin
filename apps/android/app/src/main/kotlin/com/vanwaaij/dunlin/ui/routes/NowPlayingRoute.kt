package com.vanwaaij.dunlin.ui.routes

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.navigation.NavHostController
import com.vanwaaij.dunlin.di.AppContainer
import com.vanwaaij.dunlin.ui.ContainerViewModelFactory
import com.vanwaaij.dunlin.ui.components.PlayerActions
import com.vanwaaij.dunlin.ui.components.SleepTimerSheet
import com.vanwaaij.dunlin.ui.nav.Routes
import com.vanwaaij.dunlin.ui.player.dragDownToDismiss
import com.vanwaaij.dunlin.ui.screens.NowPlayingScreen
import com.vanwaaij.dunlin.ui.screens.NowPlayingViewModel
import com.vanwaaij.dunlin.ui.screens.PlayerViewModel

@Composable
fun NowPlayingRoute(
    container: AppContainer,
    player: PlayerViewModel,
    navController: NavHostController,
    onBack: () -> Unit,
    onOpenEqualizer: () -> Unit,
) {
    val viewModel: NowPlayingViewModel = viewModel(
        factory = ContainerViewModelFactory(container) { NowPlayingViewModel(it.backend) },
    )
    val transport by player.transport.collectAsStateWithLifecycle()
    val queue by player.queue.collectAsStateWithLifecycle()
    // Collected without being read here, so the tick lands in the seek bar and the lyrics
    // pane instead of in this route.
    val position = player.position.collectAsStateWithLifecycle()
    val currentTrackId by player.currentTrackId.collectAsStateWithLifecycle()
    val lyrics by viewModel.lyrics.collectAsStateWithLifecycle()
    var sleepOpen by remember { mutableStateOf(false) }

    // Follow the current track: the lyrics request is keyed on it, so skipping reloads them.
    LaunchedEffect(currentTrackId) { viewModel.loadLyrics(currentTrackId) }

    val actions = remember(player, onOpenEqualizer) {
        PlayerActions(
            onPlayPause = player::playPause,
            onNext = player::next,
            onPrevious = player::previous,
            onSeek = player::seek,
            onCycleShuffle = player::cycleShuffle,
            onCycleRepeat = player::cycleRepeat,
            onOpenSleepTimer = { sleepOpen = true },
            onOpenEqualizer = onOpenEqualizer,
        )
    }

    val currentTrack = transport.current
    NowPlayingScreen(
        transport = transport,
        position = { position.value },
        queue = queue,
        lyrics = lyrics,
        onRetryLyrics = viewModel::retry,
        onPlayQueueItem = { player.jumpTo(it.entryId) },
        onRemoveQueueItem = { player.removeFromQueue(it.entryId) },
        onClearUserQueue = player::clearUserQueue,
        onClose = onBack,
        onOpenAlbum = {
            currentTrack?.let { navController.navigate(Routes.album(it.albumId.value)) }
        },
        onOpenArtist = {
            currentTrack?.let { navController.navigate(Routes.artist(it.artistId.value)) }
        },
        actions = actions,
        // Drag the screen down to go back, continuously. The modifier is given here rather
        // than inside the screen because only the route knows what "back" means.
        modifier = Modifier.dragDownToDismiss(onBack),
    )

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
}
