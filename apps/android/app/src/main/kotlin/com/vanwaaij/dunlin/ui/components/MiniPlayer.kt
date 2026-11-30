package com.vanwaaij.dunlin.ui.components

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Pause
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.SkipNext
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextOverflow
import com.vanwaaij.dunlin.ui.player.TransportState
import com.vanwaaij.dunlin.ui.theme.Dimens

/**
 * The compact-width player: one row above the bottom navigation, with the progress line
 * along its top edge. Tapping it opens Now Playing.
 *
 * Takes the narrow [TransportState] and a [progress] lambda rather than the whole player
 * snapshot: it sits in the shell's `bottomBar`, so recomposing it on every position tick
 * recomposed the bottom bar with it.
 */
@Composable
fun MiniPlayer(
    transport: TransportState,
    progress: () -> Float,
    onOpen: () -> Unit,
    onPlayPause: () -> Unit,
    onNext: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val track = transport.current ?: return
    Surface(
        modifier = modifier.fillMaxWidth(),
        color = MaterialTheme.colorScheme.surfaceContainerHigh,
        tonalElevation = Dimens.gapTiny,
    ) {
        Column {
            TimelineBar(fraction = progress)
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(Dimens.miniPlayerHeight)
                    .clickable(onClick = onOpen)
                    .padding(horizontal = Dimens.gap),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                CoverArt(
                    url = track.coverUrl,
                    id = track.albumId.value,
                    title = track.albumTitle,
                    modifier = Modifier.size(Dimens.miniPlayerArt),
                )
                Box(Modifier.width(Dimens.gap))
                Column(Modifier.weight(1f)) {
                    Text(
                        text = track.title,
                        style = MaterialTheme.typography.titleMedium,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Text(
                        text = track.artistName,
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                IconButton(onClick = onPlayPause) {
                    Icon(
                        imageVector = if (transport.isPlaying) Icons.Filled.Pause else Icons.Filled.PlayArrow,
                        contentDescription = if (transport.isPlaying) "Pause" else "Play",
                    )
                }
                IconButton(onClick = onNext) {
                    Icon(Icons.Filled.SkipNext, contentDescription = "Next track")
                }
            }
        }
    }
}
