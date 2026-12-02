package com.vanwaaij.dunlin.ui.routes

import android.Manifest
import android.os.Build
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import com.vanwaaij.dunlin.di.AppContainer
import com.vanwaaij.dunlin.ui.ContainerViewModelFactory
import com.vanwaaij.dunlin.ui.screens.equalizer.EqualizerScreen
import com.vanwaaij.dunlin.ui.screens.equalizer.EqualizerViewModel

/**
 * Settings → Equalizer, and Now Playing's overflow → Equalizer.
 *
 * The only Android-specific thing here is the `BLUETOOTH_CONNECT` request, and it is
 * deliberately *this* screen's: the permission buys the name of the Bluetooth output, which
 * is what lets the car and the headphones keep separate curves, and this is the only place
 * where that is worth a dialog. On API 30 and below there is no such permission and the
 * launcher is never shown, because
 * `com.vanwaaij.dunlin.ui.screens.equalizer.EqOutputNaming.canAskFor` is only true for a
 * Bluetooth output with no name — which is the API 31+ behaviour.
 *
 * Refused, nothing changes: the output keeps the generic "Bluetooth" label and its shared
 * profile, and the card stays, because the system's own second refusal is permanent and the
 * app must not try to work around it.
 */
@Composable
fun EqualizerRoute(container: AppContainer, contentPadding: PaddingValues) {
    val viewModel: EqualizerViewModel = viewModel(
        factory = ContainerViewModelFactory(container) {
            EqualizerViewModel(it.backend, it.feedback, it.activeOutput)
        },
    )
    val state by viewModel.state.collectAsStateWithLifecycle()

    val askForNames = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) {
        // Granted or not, the next route report carries the name (or does not). Re-reading
        // is enough: `AudioDeviceInfo.getProductName()` answers differently from the next
        // query onwards, and the service's callback fires on the next route change anyway.
        viewModel.refresh()
    }

    EqualizerScreen(
        state = state,
        contentPadding = contentPadding,
        onTarget = viewModel::selectTarget,
        onCreateProfile = viewModel::createProfileForCurrentOutput,
        onRemoveProfile = viewModel::removeProfile,
        onAskForOutputName = {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                askForNames.launch(Manifest.permission.BLUETOOTH_CONNECT)
            }
        },
        onPreset = viewModel::setPreset,
        onReset = viewModel::reset,
        onPreamp = viewModel::setPreamp,
        onAutoPreamp = viewModel::autoPreamp,
        onAutoHeadroom = viewModel::setAutoHeadroom,
        onSelectPoint = viewModel::selectPoint,
        onDragPoint = viewModel::dragPoint,
        onFlattenPoint = viewModel::resetPointGain,
        onAddPoint = viewModel::addPoint,
        onPointKind = viewModel::setPointKind,
        onPointFrequency = viewModel::setPointFrequency,
        onPointGain = viewModel::setPointGain,
        onPointQ = viewModel::setPointQ,
        onPointEnabled = viewModel::setPointEnabled,
        onRemovePoint = viewModel::removePoint,
    )
}
