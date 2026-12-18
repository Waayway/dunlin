package com.vanwaaij.dunlin.playback

import android.os.Bundle
import androidx.media3.common.util.UnstableApi
import androidx.media3.session.CommandButton
import androidx.media3.session.SessionCommand
import com.vanwaaij.dunlin.domain.RepeatMode
import com.vanwaaij.dunlin.domain.ShuffleMode
import com.vanwaaij.dunlin.ui.favorites.HeartState

/**
 * [MediaButtonPlan]'s specs, turned into the `CommandButton`s the session actually
 * publishes. `SLOT_OVERFLOW` for all three: the car's primary row is prev/play/next, which
 * come from `COMMAND_SEEK_TO_PREVIOUS`/`_NEXT` and `COMMAND_PLAY_PAUSE` in
 * [PlayerCommands.ALL], not from a button built here.
 */
@UnstableApi
object MediaButtonPreferences {

    fun of(
        shuffle: ShuffleMode,
        repeat: RepeatMode,
        favorite: HeartState,
        hasCurrentTrack: Boolean,
    ): List<CommandButton> = MediaButtonPlan.of(shuffle, repeat, favorite, hasCurrentTrack).map(::toCommandButton)

    private fun toCommandButton(spec: MediaButtonSpec): CommandButton = when (spec) {
        is MediaButtonSpec.PlayerAction -> CommandButton.Builder(spec.icon)
            .setPlayerCommand(spec.command, spec.parameter)
            .setDisplayName(spec.displayName)
            .setSlots(CommandButton.SLOT_OVERFLOW)
            .build()

        is MediaButtonSpec.SessionAction -> CommandButton.Builder(spec.icon)
            .setSessionCommand(SessionCommand(spec.action, Bundle.EMPTY))
            .setDisplayName(spec.displayName)
            .setEnabled(spec.isEnabled)
            .setSlots(CommandButton.SLOT_OVERFLOW)
            .build()
    }
}
