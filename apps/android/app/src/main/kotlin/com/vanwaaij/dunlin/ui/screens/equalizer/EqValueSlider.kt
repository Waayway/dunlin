package com.vanwaaij.dunlin.ui.screens.equalizer

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Slider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import com.vanwaaij.dunlin.ui.theme.Dimens
import com.vanwaaij.dunlin.ui.theme.numeric

/**
 * One labelled control: its name, its exact value, and a slider that works in the control's
 * own `0f..1f` fraction so the mapping (log for frequency and Q, linear with a detent at
 * 0 dB for gain) stays in [EqAxis] where it is unit-tested.
 *
 * A `Slider` and not the desktop's −/value/+ stepper row: a stepper is a pointer control
 * (three 32 dp targets in a row, pressed repeatedly), and the same precision on a phone
 * comes from the slider's own 48 dp thumb plus the number printed above it. The graph is
 * the coarse control, this is the fine one.
 */
@Composable
fun EqValueSlider(
    label: String,
    value: String,
    fraction: Float,
    onFraction: (Float) -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    /** A line under the slider, for the rules a disabled control has to explain. */
    note: String? = null,
) {
    Column(modifier.fillMaxWidth()) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                text = label,
                style = MaterialTheme.typography.bodyMedium,
                color = if (enabled) {
                    MaterialTheme.colorScheme.onSurface
                } else {
                    MaterialTheme.colorScheme.onSurfaceVariant
                },
                modifier = Modifier.weight(1f),
            )
            Text(
                text = value,
                style = MaterialTheme.typography.bodyMedium.numeric(),
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
        Slider(
            value = fraction,
            onValueChange = onFraction,
            enabled = enabled,
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(min = Dimens.touchTarget)
                .semantics { contentDescription = "$label, $value" },
        )
        if (note != null) {
            Text(
                text = note,
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }
}
