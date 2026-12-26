package com.vanwaaij.dunlin.ui.routes

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.navigation.NavHostController
import com.vanwaaij.dunlin.di.AppContainer
import com.vanwaaij.dunlin.notify.SystemSettingsLinks
import com.vanwaaij.dunlin.perf.showDeveloperTools
import com.vanwaaij.dunlin.ui.ContainerViewModelFactory
import com.vanwaaij.dunlin.ui.login.LoginUiState
import com.vanwaaij.dunlin.ui.login.LoginViewModel
import com.vanwaaij.dunlin.ui.nav.Routes
import com.vanwaaij.dunlin.ui.screens.SettingsScreen
import com.vanwaaij.dunlin.ui.screens.SettingsViewModel

@Composable
fun SettingsRoute(
    container: AppContainer,
    /** The shell's session gate: the account row reads and signs out through it. */
    login: LoginViewModel,
    navController: NavHostController,
    contentPadding: PaddingValues,
) {
    val viewModel: SettingsViewModel = viewModel(
        factory = ContainerViewModelFactory(container) { deps ->
            SettingsViewModel(
                store = deps.settings,
                applyLoginScenario = deps::applyLoginScenario,
                onSessionReset = login::restore,
                diagnosticsNow = deps::diagnosticsNow,
                audioCacheUsageNow = deps.backend::audioCacheUsage,
            )
        },
    )
    val settings by viewModel.state.collectAsStateWithLifecycle()
    val diagnostics by viewModel.diagnostics.collectAsStateWithLifecycle()
    val audioCacheUsage by viewModel.audioCacheUsage.collectAsStateWithLifecycle()
    val loginState by login.state.collectAsStateWithLifecycle()
    val context = LocalContext.current
    val clipboard = context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
    SettingsScreen(
        settings = settings,
        contentPadding = contentPadding,
        signedInAs = (loginState as? LoginUiState.LoggedIn)?.user,
        onSignOut = login::signOut,
        onAllowAiChange = viewModel::setAllowAiTracks,
        onQualityChange = viewModel::setQuality,
        onBufferAheadChange = viewModel::setBufferAhead,
        onAutoplayChange = viewModel::setAutoplay,
        onAudioCacheEnabledChange = viewModel::setAudioCacheEnabled,
        onAudioCacheLimitChange = viewModel::setAudioCacheLimit,
        onClearAudioCache = container::clearAudioCache,
        onCrossfadeSecsChange = viewModel::setCrossfadeSecs,
        onSpeedChange = container::setSpeed,
        audioCacheUsage = audioCacheUsage,
        onThemeChange = viewModel::setTheme,
        onReduceMotionChange = viewModel::setReduceMotion,
        onOpenCarSettings = { navController.navigate(Routes.CAR_SETTINGS) },
        onOpenEqualizer = { navController.navigate(Routes.EQUALIZER) },
        showDeveloperTools = showDeveloperTools,
        onShowFrameStatsChange = viewModel::setShowFrameStats,
        onBackendChange = viewModel::setBackend,
        onLoginScenarioChange = viewModel::setLoginScenario,
        onFakeOutputChange = viewModel::setFakeOutput,
        diagnostics = diagnostics,
        onCopyDiagnostics = {
            val text = diagnostics.asText()
            clipboard.setPrimaryClip(ClipData.newPlainText("Dunlin diagnostics", text))
        },
        onOpenNotificationSettings = { SystemSettingsLinks.openNotificationSettings(context) },
        onOpenBatterySettings = { SystemSettingsLinks.openBatterySettings(context) },
    )
}
