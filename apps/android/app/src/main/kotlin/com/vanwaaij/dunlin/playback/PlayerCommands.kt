package com.vanwaaij.dunlin.playback

import androidx.media3.common.Player
import androidx.media3.common.util.UnstableApi

/**
 * The commands [DunlinPlayer] accepts. Its own file because this list is what Android
 * Auto, the notification and the lock screen read to decide which buttons to draw: the
 * previous/next buttons appear because `COMMAND_SEEK_TO_PREVIOUS`/`_NEXT` are in here, and
 * the seek bar is draggable because `COMMAND_SEEK_IN_CURRENT_MEDIA_ITEM` is.
 *
 * Deliberately absent: video, device volume, playback speed and track selection — the
 * `Backend` has no such notion, and offering a command the player cannot honour would put
 * a dead button in the car.
 */
@UnstableApi
internal object PlayerCommands {

    val ALL: Player.Commands = Player.Commands.Builder()
        .addAll(
            Player.COMMAND_PLAY_PAUSE,
            Player.COMMAND_PREPARE,
            Player.COMMAND_STOP,
            Player.COMMAND_SEEK_TO_DEFAULT_POSITION,
            Player.COMMAND_SEEK_IN_CURRENT_MEDIA_ITEM,
            Player.COMMAND_SEEK_TO_PREVIOUS_MEDIA_ITEM,
            Player.COMMAND_SEEK_TO_PREVIOUS,
            Player.COMMAND_SEEK_TO_NEXT_MEDIA_ITEM,
            Player.COMMAND_SEEK_TO_NEXT,
            Player.COMMAND_SEEK_TO_MEDIA_ITEM,
            Player.COMMAND_SET_SHUFFLE_MODE,
            Player.COMMAND_SET_REPEAT_MODE,
            Player.COMMAND_GET_CURRENT_MEDIA_ITEM,
            Player.COMMAND_GET_TIMELINE,
            Player.COMMAND_GET_METADATA,
            Player.COMMAND_SET_MEDIA_ITEM,
            Player.COMMAND_CHANGE_MEDIA_ITEMS,
            Player.COMMAND_GET_VOLUME,
            Player.COMMAND_SET_VOLUME,
            Player.COMMAND_RELEASE,
        )
        .build()
}
