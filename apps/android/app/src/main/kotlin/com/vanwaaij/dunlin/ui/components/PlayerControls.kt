package com.vanwaaij.dunlin.ui.components

import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Bedtime
import androidx.compose.material.icons.filled.Repeat
import androidx.compose.material.icons.filled.RepeatOne
import androidx.compose.material.icons.filled.Shuffle
import androidx.compose.material.icons.filled.SkipNext
import androidx.compose.material.icons.filled.SkipPrevious
import androidx.compose.material.icons.filled.Tune
import androidx.compose.material3.FilledIconButton
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import com.vanwaaij.dunlin.domain.RepeatMode
import com.vanwaaij.dunlin.domain.ShuffleMode
import com.vanwaaij.dunlin.domain.SleepTimer
import com.vanwaaij.dunlin.ui.motion.pressScale
import com.vanwaaij.dunlin.ui.motion.rememberHaptics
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
    /**
     * Settings → Equalizer, from here (phase 18). Null leaves the button out, which is
     * what the player *bar* wants: its row is 64 dp tall beside a cover and a title, and
     * the equalizer is a settings screen, not a transport control. Now Playing has the
     * room and is where a listener notices the sound is wrong.
     *
     * An icon button in this row rather than an overflow menu: Now Playing has no overflow
     * menu to add an item to, and building one for a single destination would be a new
     * control, a new anchor and a new dismiss rule — which is not the "small addition" the
     * brief made this conditional on.
     */
    val onOpenEqualizer: (() -> Unit)? = null,
)

/**
 * Shuffle, previous, play/pause, next, repeat and the sleep timer — the bottom row of the
 * desktop-style player bar and the control block in Now Playing.
 *
 * Every button presses in on the app's spring ([PressableIconButton]); play/pause morphs
 * between the two glyphs ([PlayPauseIcon]); the three mode buttons animate their tint
 * rather than snapping it ([ToggleIcon]) and tick the phone when they change, because
 * "shuffle is now on" is otherwise a one-colour difference seen out of the corner of an eye.
 *
 * [secondaryRow] (D-23) puts the sleep timer and the equalizer on their own row under the
 * five transport buttons, instead of in the same row as them: with the equalizer button
 * (Now Playing only — [PlayerActions.onOpenEqualizer]) all seven buttons need about 392 dp,
 * which a 360 dp phone does not have. The player bar, which never has room for a second
 * row beside a cover and a title, leaves this false and keeps the one-row layout.
 */
@Composable
fun PlayerControls(
    transport: TransportState,
    actions: PlayerActions,
    modifier: Modifier = Modifier,
    showSecondary: Boolean = true,
    secondaryRow: Boolean = false,
) {
    val haptics = rememberHaptics()
    val playInteraction = remember { MutableInteractionSource() }

    val sleepAndEqualizer: @Composable () -> Unit = {
        PressableIconButton(onClick = actions.onOpenSleepTimer) {
            ToggleIcon(
                imageVector = Icons.Filled.Bedtime,
                contentDescription = "Sleep timer",
                active = transport.sleepTimer != SleepTimer.Off,
            )
        }
        actions.onOpenEqualizer?.let { open ->
            PressableIconButton(onClick = open) {
                Icon(Icons.Filled.Tune, contentDescription = "Equalizer")
            }
        }
    }

    Column(modifier = modifier, horizontalAlignment = Alignment.CenterHorizontally) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(Dimens.gapSmall, Alignment.CenterHorizontally),
        ) {
            if (showSecondary) {
                PressableIconButton(
                    onClick = {
                        haptics.toggle()
                        actions.onCycleShuffle()
                    },
                ) {
                    ToggleIcon(
                        imageVector = Icons.Filled.Shuffle,
                        contentDescription = "Shuffle: ${transport.shuffle.label}",
                        active = transport.shuffle != ShuffleMode.Off,
                    )
                }
            }
            PressableIconButton(onClick = actions.onPrevious) {
                Icon(Icons.Filled.SkipPrevious, contentDescription = "Previous track")
            }
            FilledIconButton(
                onClick = actions.onPlayPause,
                interactionSource = playInteraction,
                modifier = Modifier.size(Dimens.playButton).pressScale(playInteraction),
            ) {
                PlayPauseIcon(transport.isPlaying)
            }
            PressableIconButton(onClick = actions.onNext) {
                Icon(Icons.Filled.SkipNext, contentDescription = "Next track")
            }
            if (showSecondary) {
                PressableIconButton(
                    onClick = {
                        haptics.toggle()
                        actions.onCycleRepeat()
                    },
                ) {
                    ToggleIcon(
                        imageVector = if (transport.repeat == RepeatMode.One) {
                            Icons.Filled.RepeatOne
                        } else {
                            Icons.Filled.Repeat
                        },
                        contentDescription = "Repeat: ${transport.repeat.label}",
                        active = transport.repeat != RepeatMode.Off,
                    )
                }
                if (!secondaryRow) sleepAndEqualizer()
            }
        }
        if (showSecondary && secondaryRow) {
            Row(
                modifier = Modifier.padding(top = Dimens.gapSmall),
                horizontalArrangement = Arrangement.spacedBy(Dimens.gapSmall, Alignment.CenterHorizontally),
            ) {
                sleepAndEqualizer()
            }
        }
    }
}
