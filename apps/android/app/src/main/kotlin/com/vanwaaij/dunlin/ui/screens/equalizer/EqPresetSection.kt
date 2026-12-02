package com.vanwaaij.dunlin.ui.screens.equalizer

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import com.vanwaaij.dunlin.domain.EqPreset
import com.vanwaaij.dunlin.domain.EqualizerSettings
import com.vanwaaij.dunlin.domain.label
import com.vanwaaij.dunlin.ui.theme.Dimens
import com.vanwaaij.dunlin.ui.theme.LocalDesktopPalette

/**
 * The preset chips, the pre-amp and the automatic-headroom switch — the desktop's three
 * rows above the graph, in the desktop's own words ([EqCopy]).
 *
 * "Reset" sits with the chips and is not one of them: picking Flat keeps the drawn curve
 * and the pre-amp underneath for an A/B comparison, Reset throws both away.
 */
@Composable
fun EqPresetSection(
    settings: EqualizerSettings,
    peakBoostDb: Double,
    isFlat: Boolean,
    onPreset: (EqPreset) -> Unit,
    onReset: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(Dimens.gapSmall)) {
        Text("Preset", style = MaterialTheme.typography.titleMedium)
        Text(
            text = EqCopy.presetHint(isFlat),
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        FlowRow(
            horizontalArrangement = Arrangement.spacedBy(Dimens.gapSmall),
            verticalArrangement = Arrangement.spacedBy(Dimens.gapSmall),
        ) {
            EqPreset.entries.forEach { preset ->
                FilterChip(
                    selected = settings.preset == preset,
                    onClick = { onPreset(preset) },
                    label = { Text(preset.label) },
                )
            }
            OutlinedButton(onClick = onReset) { Text("Reset") }
        }
    }
}

/** The pre-amp slider, its peak/clip hint and the one-click "Auto preamp". */
@Composable
fun EqPreampSection(
    settings: EqualizerSettings,
    peakBoostDb: Double,
    autoPreampDb: Float,
    onPreamp: (Float) -> Unit,
    onAutoPreamp: () -> Unit,
    onAutoHeadroom: (Boolean) -> Unit,
    modifier: Modifier = Modifier,
) {
    val palette = LocalDesktopPalette.current
    val (hint, isWarning) = EqCopy.preampHint(peakBoostDb, settings.preampDb, settings.autoHeadroom)
    Column(modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(Dimens.gapSmall)) {
        EqValueSlider(
            label = "Pre-amp",
            value = EqCopy.db(settings.preampDb),
            fraction = EqAxis.preampToFraction(settings.preampDb),
            onFraction = { onPreamp(EqAxis.fractionToPreamp(it)) },
        )
        Text(
            text = hint,
            style = MaterialTheme.typography.bodySmall,
            color = if (isWarning) palette.danger else MaterialTheme.colorScheme.onSurfaceVariant,
        )
        if (peakBoostDb > 0.0) {
            OutlinedButton(onClick = onAutoPreamp) {
                Text("Auto preamp (${EqCopy.db(autoPreampDb)})")
            }
        }
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text(EqCopy.AUTO_HEADROOM_TITLE, style = MaterialTheme.typography.titleMedium)
                Text(
                    text = EqCopy.AUTO_HEADROOM_BODY,
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            Switch(checked = settings.autoHeadroom, onCheckedChange = onAutoHeadroom)
        }
    }
}
