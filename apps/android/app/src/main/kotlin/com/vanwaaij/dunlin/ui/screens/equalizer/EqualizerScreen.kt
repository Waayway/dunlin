package com.vanwaaij.dunlin.ui.screens.equalizer

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import com.vanwaaij.dunlin.domain.BandKind
import com.vanwaaij.dunlin.domain.EqEditTarget
import com.vanwaaij.dunlin.domain.EqLimits
import com.vanwaaij.dunlin.domain.EqPreset
import com.vanwaaij.dunlin.ui.theme.Dimens

/**
 * Settings → Equalizer, and Now Playing's overflow → Equalizer: the whole screen.
 *
 * Top to bottom, which is also the order of the questions a listener asks: *which output is
 * this*, *which profile am I editing*, *what shape*, *how loud*, and then the graph with the
 * selected point's exact fields under it.
 *
 * It is one `verticalScroll` column — never a `LazyColumn`. A lazy list would unmount the
 * graph when it scrolls off, which throws away the drag state mid-gesture, and there are
 * about twenty children, so there is nothing to recycle. `contentPadding` is the shell's
 * own insets, which is what keeps the bottom of the panel clear of the player bar; the
 * graph is near the top and so is never under it.
 */
@Composable
fun EqualizerScreen(
    state: EqualizerState,
    onTarget: (EqEditTarget) -> Unit,
    onCreateProfile: () -> Unit,
    onRemoveProfile: (key: String, label: String) -> Unit,
    onAskForOutputName: () -> Unit,
    onPreset: (EqPreset) -> Unit,
    onReset: () -> Unit,
    onPreamp: (Float) -> Unit,
    onAutoPreamp: () -> Unit,
    onAutoHeadroom: (Boolean) -> Unit,
    onSelectPoint: (Int) -> Unit,
    onDragPoint: (index: Int, hz: Float, gainDb: Float) -> Unit,
    onFlattenPoint: (Int) -> Unit,
    onAddPoint: (hz: Float, gainDb: Float) -> Unit,
    onPointKind: (index: Int, kind: BandKind) -> Unit,
    onPointFrequency: (index: Int, hz: Float) -> Unit,
    onPointGain: (index: Int, gainDb: Float) -> Unit,
    onPointQ: (index: Int, q: Float) -> Unit,
    onPointEnabled: (index: Int, enabled: Boolean) -> Unit,
    onRemovePoint: (Int) -> Unit,
    modifier: Modifier = Modifier,
    contentPadding: PaddingValues = PaddingValues(),
) {
    Column(
        modifier = modifier
            .fillMaxWidth()
            .verticalScroll(rememberScrollState())
            .padding(contentPadding)
            .padding(Dimens.gutter),
        verticalArrangement = Arrangement.spacedBy(Dimens.gap),
    ) {
        EqOutputSection(
            state = state,
            onTarget = onTarget,
            onCreateProfile = onCreateProfile,
            onRemoveProfile = onRemoveProfile,
            onAskForOutputName = onAskForOutputName,
        )

        HorizontalDivider()

        EqPresetSection(
            settings = state.settings,
            peakBoostDb = state.peakBoostDb,
            isFlat = state.isFlat,
            onPreset = onPreset,
            onReset = onReset,
        )

        EqPreampSection(
            settings = state.settings,
            peakBoostDb = state.peakBoostDb,
            autoPreampDb = state.autoPreampDb,
            onPreamp = onPreamp,
            onAutoPreamp = onAutoPreamp,
            onAutoHeadroom = onAutoHeadroom,
        )

        HorizontalDivider()

        EqGraph(
            state = state,
            onSelect = onSelectPoint,
            onDrag = onDragPoint,
            onFlatten = onFlattenPoint,
            onAdd = onAddPoint,
            onQ = onPointQ,
        )
        Text(
            text = EqCopy.GRAPH_HELP,
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        OutlinedButton(
            onClick = { onAddPoint(NEW_POINT_HZ, 0f) },
            enabled = state.canAddPoint,
        ) {
            Text(
                if (state.canAddPoint) {
                    "Add point"
                } else {
                    "Add point (${EqLimits.MAX_POINTS} is the most)"
                },
            )
        }

        HorizontalDivider()

        val selected = state.selectedPoint
        if (selected == null) {
            Text(
                text = "No points yet.",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        } else {
            EqPointPanel(
                index = state.selected,
                point = selected,
                canRemove = state.canRemovePoint,
                onKind = { onPointKind(state.selected, it) },
                onFrequency = { onPointFrequency(state.selected, it) },
                onGain = { onPointGain(state.selected, it) },
                onQ = { onPointQ(state.selected, it) },
                onEnabled = { onPointEnabled(state.selected, it) },
                onRemove = { onRemovePoint(state.selected) },
            )
        }
    }
}

/**
 * Where the "Add point" button puts a new point: 1 kHz, the middle of the audible range
 * and `EqPoint`'s own neutral default frequency. A long-press on the graph puts it where
 * the finger was instead.
 */
private const val NEW_POINT_HZ = 1_000f
