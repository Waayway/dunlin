package com.vanwaaij.dunlin.playback

import androidx.media3.common.Player
import com.vanwaaij.dunlin.domain.PlaybackStatus
import com.vanwaaij.dunlin.domain.RepeatMode
import com.vanwaaij.dunlin.domain.ShuffleMode

/**
 * The translation between the app's domain transport and Media3's `Player` constants, in
 * one pure place so it is unit-tested instead of being spread over the player.
 *
 * The asymmetry worth knowing: Media3 has one boolean for shuffle, the app has four modes
 * (phase 7c's "keep album runs" / "keep artist runs"). Turning Media3's switch on must not
 * throw away a run-keeping mode the owner picked in the app, which is why
 * [shuffleFrom] takes the current mode as well.
 */
object TransportMapping {

    fun repeatTo(mode: RepeatMode): Int = when (mode) {
        RepeatMode.Off -> Player.REPEAT_MODE_OFF
        RepeatMode.All -> Player.REPEAT_MODE_ALL
        RepeatMode.One -> Player.REPEAT_MODE_ONE
    }

    fun repeatFrom(value: Int): RepeatMode = when (value) {
        Player.REPEAT_MODE_ALL -> RepeatMode.All
        Player.REPEAT_MODE_ONE -> RepeatMode.One
        else -> RepeatMode.Off
    }

    fun shuffleTo(mode: ShuffleMode): Boolean = mode != ShuffleMode.Off

    fun shuffleFrom(enabled: Boolean, current: ShuffleMode): ShuffleMode = when {
        !enabled -> ShuffleMode.Off
        current != ShuffleMode.Off -> current
        else -> ShuffleMode.Tracks
    }

    /** `STATE_IDLE` only when there is genuinely nothing loaded. */
    fun playbackState(status: PlaybackStatus, hasItem: Boolean): Int = when {
        !hasItem -> Player.STATE_IDLE
        status == PlaybackStatus.Buffering -> Player.STATE_BUFFERING
        else -> Player.STATE_READY
    }

    fun playWhenReady(status: PlaybackStatus): Boolean = status == PlaybackStatus.Playing
}
