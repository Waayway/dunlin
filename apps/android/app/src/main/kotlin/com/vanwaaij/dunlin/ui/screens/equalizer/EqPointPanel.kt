package com.vanwaaij.dunlin.ui.screens.equalizer

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.FilledIconToggleButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import com.vanwaaij.dunlin.domain.BandKind
import com.vanwaaij.dunlin.domain.EqLimits
import com.vanwaaij.dunlin.domain.EqPoint
import com.vanwaaij.dunlin.domain.label
import com.vanwaaij.dunlin.domain.usesGain
import com.vanwaaij.dunlin.ui.theme.Dimens
import com.vanwaaij.dunlin.ui.theme.DesktopEqPointColors
import com.vanwaaij.dunlin.ui.theme.LocalDesktopPalette
import com.vanwaaij.dunlin.ui.theme.eqPointColors

/**
 * The selected point's exact fields, under the graph: its five kinds as icon buttons, then
 * Frequency, Gain and Q with their exact values, an enabled switch and Remove.
 *
 * **The layout at 360 dp.** The rows stack, one control per row, each one a label line over
 * a full-width slider with the value at the end: a phone's narrowest common width (360 dp)
 * minus two `Dimens.gutter`s (16 dp each) leaves 328 dp, and a label + 200 dp slider +
 * 72 dp value would be 300 dp *before* any gap — it fits only by accident, and not at all
 * at a larger font scale. Stacked, the slider gets the whole 328 dp at 360 dp and 379 dp at
 * 411 dp (a Pixel's width), which is wider than the desktop's own 200 dp field slider, so
 * the drag resolution on the phone is better than on the desktop rather than worse.
 */
@Composable
fun EqPointPanel(
    index: Int,
    point: EqPoint,
    canRemove: Boolean,
    onKind: (BandKind) -> Unit,
    onFrequency: (Float) -> Unit,
    onGain: (Float) -> Unit,
    onQ: (Float) -> Unit,
    onEnabled: (Boolean) -> Unit,
    onRemove: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val palette = LocalDesktopPalette.current
    Column(modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(Dimens.gapSmall)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                text = "Point ${index + 1}",
                style = MaterialTheme.typography.titleMedium,
                modifier = Modifier.weight(1f),
            )
            Text(
                text = point.kind.label,
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }

        Row(horizontalArrangement = Arrangement.spacedBy(Dimens.gapSmall)) {
            BandKind.entries.forEach { kind ->
                val selected = kind == point.kind
                FilledIconToggleButton(
                    checked = selected,
                    onCheckedChange = { onKind(kind) },
                    shape = CircleShape,
                    colors = IconButtonDefaults.filledIconToggleButtonColors(),
                    modifier = Modifier
                        .size(Dimens.touchTarget)
                        .semantics { contentDescription = kind.label },
                ) {
                    EqFilterGlyph(
                        kind = kind,
                        color = if (selected) {
                            MaterialTheme.colorScheme.onPrimary
                        } else {
                            MaterialTheme.colorScheme.onSurfaceVariant
                        },
                    )
                }
            }
        }

        EqValueSlider(
            label = "Frequency",
            value = EqCopy.hz(point.frequencyHz),
            fraction = EqAxis.hzToFraction(point.frequencyHz),
            onFraction = { onFrequency(EqAxis.fractionToHz(it)) },
        )

        EqValueSlider(
            label = EqCopy.gainLabel(point.kind),
            value = EqCopy.db(point.gainDb),
            fraction = EqAxis.gainToSliderFraction(point.gainDb),
            onFraction = { onGain(EqAxis.fractionToGainSlider(it)) },
            enabled = point.kind.usesGain,
            // The one place the kind's own rule has to be *said* rather than enforced:
            // the engine ignores gain for a cutoff, so a live slider would be a lie.
            note = if (point.kind.usesGain) null else "A cutoff has a slope, not a level.",
        )

        EqValueSlider(
            label = "Q",
            value = EqCopy.q(point.q),
            fraction = EqAxis.qToFraction(point.q),
            onFraction = { onQ(EqAxis.fractionToQ(it)) },
            note = "How wide the band is: ${"%.2f".format(EqAxis.qBandwidthOctaves(point.q))} octaves.",
        )

        Row(verticalAlignment = Alignment.CenterVertically) {
            Text("Enabled", style = MaterialTheme.typography.bodyMedium, modifier = Modifier.weight(1f))
            Switch(checked = point.enabled, onCheckedChange = onEnabled)
        }

        TextButton(onClick = onRemove, enabled = canRemove) {
            Text(
                text = if (canRemove) {
                    "Remove this point"
                } else {
                    "Remove (the last ${EqLimits.MIN_POINTS} point stays)"
                },
                color = if (canRemove) palette.danger else MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }
}

/** The handle colour of point `index`, so a heading can match its dot on the graph. */
@Composable
internal fun pointColor(index: Int) =
    DesktopEqPointColors.of(LocalDesktopPalette.current.eqPointColors, index)
