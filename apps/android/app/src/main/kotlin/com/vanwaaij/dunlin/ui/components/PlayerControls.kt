package com.vanwaaij.dunlin.ui.components

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.size
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Bedtime
import androidx.compose.material.icons.filled.Pause
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Repeat
import androidx.compose.material.icons.filled.RepeatOne
import androidx.compose.material.icons.filled.Shuffle
import androidx.compose.material.icons.filled.SkipNext
import androidx.compose.material.icons.filled.SkipPrevious
import androidx.compose.material3.FilledIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import com.vanwaaij.dunlin.domain.RepeatMode
import com.vanwaaij.dunlin.domain.ShuffleMode
import com.vanwaaij.dunlin.domain.SleepTimer
import com.vanwaaij.dunlin.ui.player.TransportState
import com.vanwaaij.dunlin.ui.theme.Dimens

/** The transport callbacks a player surface needs. One object, so every surface agrees. */
data class PlayerActions(
    val onPlayPause: () -> Unit,
    val onNext: () -> Unit,
    val onPrevious: () -> Unit,
    val onSeek: (Long) -> Unit,
    val onCycleShuffle: () -> Unit,
    val onCycleRepeat: () -> Unit,
    val onOpenSleepTimer: () -> Unit,
)

/**
 * Shuffle, previous, play/pause, next, repeat and the sleep timer — the bottom row of the
 * desktop-style player bar and the control block in Now Playing.
 */
@Composable
fun PlayerControls(
    transport: TransportState,
    actions: PlayerActions,
    modifier: Modifier = Modifier,
    showSecondary: Boolean = true,
) {
    val scheme = MaterialTheme.colorScheme
    Row(
        modifier = modifier,
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(Dimens.gapSmall, Alignment.CenterHorizontally),
    ) {
        if (showSecondary) {
            IconButton(onClick = actions.onCycleShuffle) {
                Icon(
                    imageVector = Icons.Filled.Shuffle,
                    contentDescription = "Shuffle: ${transport.shuffle.label}",
                    tint = if (transport.shuffle == ShuffleMode.Off) scheme.onSurfaceVariant else scheme.primary,
                )
            }
        }
        IconButton(onClick = actions.onPrevious) {
            Icon(Icons.Filled.SkipPrevious, contentDescription = "Previous track")
        }
        FilledIconButton(onClick = actions.onPlayPause, modifier = Modifier.size(Dimens.playButton)) {
            Icon(
                imageVector = if (transport.isPlaying) Icons.Filled.Pause else Icons.Filled.PlayArrow,
                contentDescription = if (transport.isPlaying) "Pause" else "Play",
            )
        }
        IconButton(onClick = actions.onNext) {
            Icon(Icons.Filled.SkipNext, contentDescription = "Next track")
        }
        if (showSecondary) {
            IconButton(onClick = actions.onCycleRepeat) {
                Icon(
                    imageVector = if (transport.repeat == RepeatMode.One) Icons.Filled.RepeatOne else Icons.Filled.Repeat,
                    contentDescription = "Repeat: ${transport.repeat.label}",
                    tint = if (transport.repeat == RepeatMode.Off) scheme.onSurfaceVariant else scheme.primary,
                )
            }
            IconButton(onClick = actions.onOpenSleepTimer) {
                Icon(
                    imageVector = Icons.Filled.Bedtime,
                    contentDescription = "Sleep timer",
                    tint = if (transport.sleepTimer == SleepTimer.Off) {
                        scheme.onSurfaceVariant
                    } else {
                        scheme.primary
                    },
                )
            }
        }
    }
}
