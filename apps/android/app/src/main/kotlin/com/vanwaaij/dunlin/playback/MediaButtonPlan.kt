package com.vanwaaij.dunlin.playback

import androidx.media3.common.Player
import androidx.media3.common.util.UnstableApi
import androidx.media3.session.CommandButton
import com.vanwaaij.dunlin.domain.RepeatMode
import com.vanwaaij.dunlin.domain.ShuffleMode
import com.vanwaaij.dunlin.ui.favorites.HeartState

/**
 * What Android Auto, the notification and the lock screen should offer beyond play/pause
 * and skip, worked out from the player's own state: shuffle, repeat and the heart.
 *
 * Pure — no `CommandButton` is built here, which is what lets a JVM test check icons, order
 * and commands with no device (see [MediaButtonSpec]'s doc comment). [MediaButtonPreferences]
 * is the thin layer that turns this plan into what Media3 actually publishes.
 */
@UnstableApi
object MediaButtonPlan {

    fun of(
        shuffle: ShuffleMode,
        repeat: RepeatMode,
        favorite: HeartState,
        hasCurrentTrack: Boolean,
    ): List<MediaButtonSpec> = listOf(
        shuffleButton(shuffle),
        repeatButton(repeat),
        favoriteButton(favorite, hasCurrentTrack),
    )

    /** off -> all -> one -> off, the cycle a tap on the repeat button steps through. */
    fun nextRepeat(mode: RepeatMode): RepeatMode = when (mode) {
        RepeatMode.Off -> RepeatMode.All
        RepeatMode.All -> RepeatMode.One
        RepeatMode.One -> RepeatMode.Off
    }

    private fun shuffleButton(mode: ShuffleMode): MediaButtonSpec.PlayerAction {
        val enabled = TransportMapping.shuffleTo(mode)
        return MediaButtonSpec.PlayerAction(
            icon = if (enabled) CommandButton.ICON_SHUFFLE_ON else CommandButton.ICON_SHUFFLE_OFF,
            displayName = "Shuffle",
            command = Player.COMMAND_SET_SHUFFLE_MODE,
            parameter = !enabled,
        )
    }

    private fun repeatButton(mode: RepeatMode): MediaButtonSpec.PlayerAction {
        val icon = when (mode) {
            RepeatMode.Off -> CommandButton.ICON_REPEAT_OFF
            RepeatMode.All -> CommandButton.ICON_REPEAT_ALL
            RepeatMode.One -> CommandButton.ICON_REPEAT_ONE
        }
        return MediaButtonSpec.PlayerAction(
            icon = icon,
            displayName = "Repeat",
            command = Player.COMMAND_SET_REPEAT_MODE,
            parameter = TransportMapping.repeatTo(nextRepeat(mode)),
        )
    }

    /** Unfilled for [HeartState.NotLiked] and [HeartState.Unknown] alike — a track the app
     * has no answer for yet is not shown as "not liked". */
    private fun favoriteButton(state: HeartState, hasCurrentTrack: Boolean): MediaButtonSpec.SessionAction =
        MediaButtonSpec.SessionAction(
            icon = if (state == HeartState.Liked) CommandButton.ICON_HEART_FILLED else CommandButton.ICON_HEART_UNFILLED,
            displayName = "Favorite",
            action = FavoriteCommand.ACTION,
            isEnabled = hasCurrentTrack,
        )
}
