package com.vanwaaij.dunlin.ui

import android.Manifest
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.material3.SnackbarDuration
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import com.vanwaaij.dunlin.di.SettingsStore
import com.vanwaaij.dunlin.notify.NotificationAccess
import com.vanwaaij.dunlin.notify.NotificationAccessReader
import com.vanwaaij.dunlin.notify.NotificationPermission
import com.vanwaaij.dunlin.playback.ServiceLog
import kotlinx.coroutines.launch

/**
 * Asks for `POST_NOTIFICATIONS` at the **first play**, once, with a sentence of reason.
 *
 * Not at launch: a permission dialog on the first frame asks the user to agree to something
 * they have no reason for yet. The reason here is the one in [NotificationPermission.RATIONALE],
 * shown as a snackbar immediately before the system dialog so the dialog is not the first
 * thing the user sees. A refusal is remembered in [SettingsStore] and never asked again.
 *
 * **Playback does not depend on any of this.** A `mediaPlayback` foreground service may run
 * with its notification hidden, so a denial costs the lock-screen controls and nothing else
 * — which is why this composable has no second attempt, no explanatory dialog and no way to
 * block the music.
 *
 * It draws nothing: it is a gate placed in the shell, which is where `isPlaying` is already
 * collected.
 */
@Composable
fun NotificationPermissionGate(settings: SettingsStore, isPlaying: Boolean) {
    if (!NotificationAccessReader.isRuntimePermission) return
    val context = LocalContext.current
    val snackbar = LocalSnackbar.current
    var asked by remember { mutableStateOf(false) }

    val launcher = rememberLauncherForActivityResult(
        ActivityResultContracts.RequestPermission(),
    ) { granted ->
        val answer = NotificationPermission.afterAnswer(granted)
        if (answer == NotificationAccess.Denied) settings.setNotificationDenied(true)
        ServiceLog.info("notifications: ${NotificationPermission.describe(answer)}")
    }

    LaunchedEffect(isPlaying, asked) {
        if (asked || !isPlaying) return@LaunchedEffect
        asked = true
        val access = NotificationAccessReader.read(context, settings.current.notificationDenied)
        if (!NotificationPermission.shouldRequest(access, startedPlaying = true)) {
            return@LaunchedEffect
        }
        // The rationale is launched rather than awaited: `showSnackbar` suspends until it
        // is dismissed, and the sentence is meant to be read *beside* the system dialog,
        // not four seconds before it.
        launch {
            snackbar.showSnackbar(
                message = NotificationPermission.RATIONALE,
                duration = SnackbarDuration.Short,
            )
        }
        launcher.launch(Manifest.permission.POST_NOTIFICATIONS)
    }
}
