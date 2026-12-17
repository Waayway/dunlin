package com.vanwaaij.dunlin.ui.components

import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Slider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Size
import com.vanwaaij.dunlin.domain.DurationFormat
import com.vanwaaij.dunlin.ui.player.PlaybackPosition
import com.vanwaaij.dunlin.ui.theme.Dimens
import com.vanwaaij.dunlin.ui.theme.numeric

/**
 * The seek bar with elapsed and remaining time, the top row of the desktop-style player
 * bar. While the thumb is held it shows the dragged position, not the backend's, so the
 * handle does not fight the position ticks.
 *
 * [position] is a lambda, not a value: this composable is the only place the playback
 * position is read, so a tick invalidates the seek bar and the two labels and nothing above
 * them. Hand it `{ positionState.value }` from a `collectAsStateWithLifecycle` that the
 * caller never reads itself.
 */
@Composable
fun Timeline(
    position: () -> PlaybackPosition,
    onSeek: (Long) -> Unit,
    modifier: Modifier = Modifier,
    showTimes: Boolean = true,
) {
    var dragging by remember { mutableStateOf(false) }
    var dragFraction by remember { mutableStateOf(0f) }
    val current = position()
    val durationMs = current.durationMs
    val shown = if (dragging) dragFraction else current.fraction

    Row(modifier = modifier.fillMaxWidth()) {
        if (showTimes) {
            Text(
                text = DurationFormat.clock((shown * durationMs).toLong()),
                style = MaterialTheme.typography.bodySmall.numeric(),
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
        Slider(
            value = shown,
            onValueChange = {
                dragging = true
                dragFraction = it
            },
            onValueChangeFinished = {
                dragging = false
                onSeek((dragFraction * durationMs).toLong())
            },
            enabled = durationMs > 0,
            modifier = Modifier.weight(1f),
        )
        if (showTimes) {
            Text(
                text = "-" + DurationFormat.clock(((1f - shown) * durationMs).toLong()),
                style = MaterialTheme.typography.bodySmall.numeric(),
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }
}

/**
 * The thin, non-interactive progress line the mini player draws along its top edge.
 *
 * [fraction] is read inside `drawBehind`, so a tick invalidates the *draw* phase only: no
 * recomposition, no re-layout, and no state read at all in the mini player around it.
 */
@Composable
fun TimelineBar(fraction: () -> Float, modifier: Modifier = Modifier) {
    val trackColor = MaterialTheme.colorScheme.surfaceContainerHighest
    val progressColor = MaterialTheme.colorScheme.primary
    Spacer(
        modifier = modifier
            .fillMaxWidth()
            .height(Dimens.timelineHeight)
            .clip(MaterialTheme.shapes.extraSmall)
            .drawBehind {
                drawRect(trackColor)
                drawRect(progressColor, size = Size(size.width * fraction(), size.height))
            },
    )
}
