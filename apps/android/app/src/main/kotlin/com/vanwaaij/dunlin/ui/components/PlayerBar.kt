package com.vanwaaij.dunlin.ui.components

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextOverflow
import com.vanwaaij.dunlin.ui.motion.pressScaleClickable
import com.vanwaaij.dunlin.ui.player.PlaybackPosition
import com.vanwaaij.dunlin.ui.player.TransportState
import com.vanwaaij.dunlin.ui.theme.Dimens

/**
 * The medium/expanded-width player bar, laid out like the desktop one: the timeline on the
 * top row across the full width, the track and the transport controls on the row below.
 *
 * [position] is passed straight through to [Timeline], which is the only composable that
 * reads it.
 */
@Composable
fun PlayerBar(
    transport: TransportState,
    position: () -> PlaybackPosition,
    actions: PlayerActions,
    onOpen: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val track = transport.current ?: return
    Surface(
        modifier = modifier.fillMaxWidth(),
        color = MaterialTheme.colorScheme.surfaceContainerHigh,
        tonalElevation = Dimens.gapTiny,
    ) {
        Column(Modifier.padding(horizontal = Dimens.gutter, vertical = Dimens.gapSmall)) {
            Timeline(position = position, onSeek = actions.onSeek)
            Row(verticalAlignment = Alignment.CenterVertically) {
                Row(
                    modifier = Modifier.weight(1f).pressScaleClickable(onOpen),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    CoverArt(
                        url = track.coverUrl,
                        id = track.albumId.value,
                        title = track.albumTitle,
                        modifier = Modifier.size(Dimens.miniPlayerArt),
                    )
                    Box(Modifier.width(Dimens.gap))
                    Column {
                        Text(
                            text = track.title,
                            style = MaterialTheme.typography.titleMedium,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Text(
                            text = "${track.artistName} · ${track.albumTitle}",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }
                PlayerControls(transport = transport, actions = actions)
                Box(Modifier.weight(1f))
            }
        }
    }
}
