package com.vanwaaij.dunlin.playback

import androidx.media3.common.Player
import androidx.media3.session.CommandButton
import com.vanwaaij.dunlin.domain.RepeatMode
import com.vanwaaij.dunlin.domain.ShuffleMode
import com.vanwaaij.dunlin.ui.favorites.HeartState
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * What Android Auto, the notification and the lock screen should offer beyond play/pause
 * and skip — built as [MediaButtonSpec]s, not `CommandButton`s, so this runs with no device
 * (see [MediaButtonSpec]'s doc comment for why `CommandButton` itself cannot).
 */
class MediaButtonPlanTest {

    @Test
    fun `shuffle, repeat, then the heart, in that order`() {
        val plan = MediaButtonPlan.of(ShuffleMode.Off, RepeatMode.Off, HeartState.Unknown, hasCurrentTrack = true)
        assertEquals(3, plan.size)
        assertTrue(plan[0] is MediaButtonSpec.PlayerAction)
        assertTrue(plan[1] is MediaButtonSpec.PlayerAction)
        assertTrue(plan[2] is MediaButtonSpec.SessionAction)
    }

    // ---- shuffle ----

    @Test
    fun `the shuffle icon reflects whether shuffle is on, and the tap flips it`() {
        val off = shuffleSpec(ShuffleMode.Off)
        assertEquals(CommandButton.ICON_SHUFFLE_OFF, off.icon)
        assertEquals(Player.COMMAND_SET_SHUFFLE_MODE, off.command)
        assertEquals(true, off.parameter)

        val on = shuffleSpec(ShuffleMode.Tracks)
        assertEquals(CommandButton.ICON_SHUFFLE_ON, on.icon)
        assertEquals(false, on.parameter)
    }

    @Test
    fun `a run-keeping shuffle mode still reads as on`() {
        assertEquals(CommandButton.ICON_SHUFFLE_ON, shuffleSpec(ShuffleMode.AlbumRuns).icon)
        assertEquals(CommandButton.ICON_SHUFFLE_ON, shuffleSpec(ShuffleMode.ArtistRuns).icon)
    }

    // ---- repeat ----

    @Test
    fun `repeat cycles off, all, one, off`() {
        assertEquals(RepeatMode.All, MediaButtonPlan.nextRepeat(RepeatMode.Off))
        assertEquals(RepeatMode.One, MediaButtonPlan.nextRepeat(RepeatMode.All))
        assertEquals(RepeatMode.Off, MediaButtonPlan.nextRepeat(RepeatMode.One))
    }

    @Test
    fun `the repeat icon reflects the current mode, and the tap sets the next one`() {
        val off = repeatSpec(RepeatMode.Off)
        assertEquals(CommandButton.ICON_REPEAT_OFF, off.icon)
        assertEquals(Player.COMMAND_SET_REPEAT_MODE, off.command)
        assertEquals(Player.REPEAT_MODE_ALL, off.parameter)

        val all = repeatSpec(RepeatMode.All)
        assertEquals(CommandButton.ICON_REPEAT_ALL, all.icon)
        assertEquals(Player.REPEAT_MODE_ONE, all.parameter)

        val one = repeatSpec(RepeatMode.One)
        assertEquals(CommandButton.ICON_REPEAT_ONE, one.icon)
        assertEquals(Player.REPEAT_MODE_OFF, one.parameter)
    }

    // ---- the heart / custom command mapping ----

    @Test
    fun `the heart is filled only when liked, and unfilled for not-liked and unknown alike`() {
        assertEquals(CommandButton.ICON_HEART_FILLED, favoriteSpec(HeartState.Liked).icon)
        assertEquals(CommandButton.ICON_HEART_UNFILLED, favoriteSpec(HeartState.NotLiked).icon)
        assertEquals(CommandButton.ICON_HEART_UNFILLED, favoriteSpec(HeartState.Unknown).icon)
    }

    @Test
    fun `the heart always sends the same custom command, enabled only with a current track`() {
        HeartState.entries.forEach { state ->
            assertEquals(FavoriteCommand.ACTION, favoriteSpec(state, hasCurrentTrack = true).action)
            assertTrue(favoriteSpec(state, hasCurrentTrack = true).isEnabled)
            assertFalse(favoriteSpec(state, hasCurrentTrack = false).isEnabled)
        }
    }

    private fun shuffleSpec(mode: ShuffleMode): MediaButtonSpec.PlayerAction =
        MediaButtonPlan.of(mode, RepeatMode.Off, HeartState.Unknown, hasCurrentTrack = true)[0]
            as MediaButtonSpec.PlayerAction

    private fun repeatSpec(mode: RepeatMode): MediaButtonSpec.PlayerAction =
        MediaButtonPlan.of(ShuffleMode.Off, mode, HeartState.Unknown, hasCurrentTrack = true)[1]
            as MediaButtonSpec.PlayerAction

    private fun favoriteSpec(state: HeartState, hasCurrentTrack: Boolean = true): MediaButtonSpec.SessionAction =
        MediaButtonPlan.of(ShuffleMode.Off, RepeatMode.Off, state, hasCurrentTrack)[2]
            as MediaButtonSpec.SessionAction
}
