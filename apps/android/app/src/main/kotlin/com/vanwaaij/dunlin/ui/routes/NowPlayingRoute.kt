package com.vanwaaij.dunlin.ui.routes

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import com.vanwaaij.dunlin.di.AppContainer
import com.vanwaaij.dunlin.domain.PlaySource
import com.vanwaaij.dunlin.ui.ContainerViewModelFactory
import com.vanwaaij.dunlin.ui.components.PlayerActions
import com.vanwaaij.dunlin.ui.components.SleepTimerSheet
import com.vanwaaij.dunlin.ui.nav.WidthClass
import com.vanwaaij.dunlin.ui.screens.NowPlayingScreen
import com.vanwaaij.dunlin.ui.screens.NowPlayingViewModel
import com.vanwaaij.dunlin.ui.screens.PlayerViewModel

@Composable
fun NowPlayingRoute(
    container: AppContainer,
    player: PlayerViewModel,
    widthClass: WidthClass,
) {
    val viewModel: NowPlayingViewModel = viewModel(
        factory = ContainerViewModelFactory(container) { NowPlayingViewModel(it.backend) },
    )
    val state by player.state.collectAsStateWithLifecycle()
    val lyrics by viewModel.lyrics.collectAsStateWithLifecycle()
    var sleepOpen by remember { mutableStateOf(false) }

    // Follow the current track: the lyrics request is keyed on it, so skipping reloads them.
    LaunchedEffect(state.current?.id) { viewModel.loadLyrics(state.current?.id) }

    NowPlayingScreen(
        state = state,
        lyrics = lyrics,
        widthClass = widthClass,
        onRetryLyrics = viewModel::retry,
        onPlayQueueItem = { player.play(PlaySource.SingleTrack(it.track.id)) },
        onRemoveQueueItem = { player.removeFromQueue(it.entryId) },
        actions = PlayerActions(
            onPlayPause = player::playPause,
            onNext = player::next,
            onPrevious = player::previous,
            onSeek = player::seek,
            onCycleShuffle = player::cycleShuffle,
            onCycleRepeat = player::cycleRepeat,
            onOpenSleepTimer = { sleepOpen = true },
        ),
    )

    if (sleepOpen) {
        SleepTimerSheet(
            current = state.sleepTimer,
            countdown = null,
            onSelect = {
                player.setSleepTimer(it)
                sleepOpen = false
            },
            onDismiss = { sleepOpen = false },
        )
    }
}
