package com.vanwaaij.dunlin.perf

import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.State
import androidx.compose.ui.Modifier
import com.vanwaaij.dunlin.ui.theme.Dimens

/**
 * The frame-stats readout, shown only while the debug/staging switch is on and only once a
 * line has been produced. [line] is read here and nowhere else, so the twice-a-second
 * update recomposes this one composable instead of the screen behind it.
 *
 * Logcat is the real output (`adb logcat -s DunlinJank`); this is for glancing at the phone
 * while scrolling.
 */
@Composable
fun FrameStatsOverlay(line: State<String>, modifier: Modifier = Modifier) {
    val text = line.value
    if (text.isEmpty()) return
    Surface(
        modifier = modifier.padding(Dimens.gapSmall),
        color = MaterialTheme.colorScheme.surfaceContainerHighest,
        shape = MaterialTheme.shapes.extraSmall,
    ) {
        Text(
            text = text,
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            modifier = Modifier.padding(horizontal = Dimens.gapSmall, vertical = Dimens.gapTiny),
        )
    }
}
