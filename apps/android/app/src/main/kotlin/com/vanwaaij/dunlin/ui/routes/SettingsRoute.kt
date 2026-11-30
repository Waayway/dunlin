package com.vanwaaij.dunlin.ui.routes

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import com.vanwaaij.dunlin.di.AppContainer
import com.vanwaaij.dunlin.perf.PerfTools
import com.vanwaaij.dunlin.ui.ContainerViewModelFactory
import com.vanwaaij.dunlin.ui.screens.SettingsScreen
import com.vanwaaij.dunlin.ui.screens.SettingsViewModel

@Composable
fun SettingsRoute(container: AppContainer, contentPadding: PaddingValues) {
    val viewModel: SettingsViewModel = viewModel(
        factory = ContainerViewModelFactory(container) { SettingsViewModel(it.settings) },
    )
    val settings by viewModel.state.collectAsStateWithLifecycle()
    SettingsScreen(
        settings = settings,
        contentPadding = contentPadding,
        onAllowAiChange = viewModel::setAllowAiTracks,
        onQualityChange = viewModel::setQuality,
        onThemeChange = viewModel::setTheme,
        showFrameStatsSwitch = PerfTools.available,
        onShowFrameStatsChange = viewModel::setShowFrameStats,
    )
}
