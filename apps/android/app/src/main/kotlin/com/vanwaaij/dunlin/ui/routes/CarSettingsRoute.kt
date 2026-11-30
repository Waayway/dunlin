package com.vanwaaij.dunlin.ui.routes

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.media3.common.util.UnstableApi
import com.vanwaaij.dunlin.car.AndroidAutoSettings
import com.vanwaaij.dunlin.di.AppContainer
import com.vanwaaij.dunlin.playback.PlaybackService
import com.vanwaaij.dunlin.ui.ContainerViewModelFactory
import com.vanwaaij.dunlin.ui.screens.CarSettingsScreen
import com.vanwaaij.dunlin.ui.screens.CarSettingsViewModel

/**
 * Settings > Android Auto and car.
 *
 * `@OptIn(UnstableApi)`: the only Media3 surface this route touches is
 * [PlaybackService.testResume], and the service is `@UnstableApi` because
 * `SimpleBasePlayer` is. Opting in here keeps the marker from leaking into the rest of the
 * UI.
 */
@androidx.annotation.OptIn(markerClass = [UnstableApi::class])
@Composable
fun CarSettingsRoute(container: AppContainer, contentPadding: PaddingValues) {
    val context = LocalContext.current
    val viewModel: CarSettingsViewModel = viewModel(
        factory = ContainerViewModelFactory(container) {
            CarSettingsViewModel(it.settings, it.car, it.backend)
        },
    )
    val state by viewModel.state.collectAsStateWithLifecycle()
    CarSettingsScreen(
        state = state,
        playlists = state.playlists,
        contentPadding = contentPadding,
        onOpenAndroidAutoSettings = { AndroidAutoSettings.open(context, container.car.log) },
        onChoiceChange = viewModel::setChoice,
        onPlaylistChange = viewModel::setPlaylistId,
        onWithinHoursChange = viewModel::setWithinHours,
        onFadeSecondsChange = viewModel::setFadeSeconds,
        onTestResume = {
            // Goes through the service, so this exercises the real path: service start,
            // session restore, policy, notification.
            PlaybackService.testResume(context)
            viewModel.refreshStored()
        },
        onClearStored = viewModel::clearStoredSession,
    )
}
