package com.vanwaaij.dunlin.playback

/**
 * The custom `SessionCommand` the heart button sends. Android Auto's controller (and every
 * other controller — the notification, the lock screen) only gets a working heart because
 * [DunlinSessionCallback.onConnect] adds this to the session commands it grants; a
 * controller never offered the command cannot execute the button at all.
 */
object FavoriteCommand {
    const val ACTION: String = "com.vanwaaij.dunlin.TOGGLE_FAVORITE"
}
