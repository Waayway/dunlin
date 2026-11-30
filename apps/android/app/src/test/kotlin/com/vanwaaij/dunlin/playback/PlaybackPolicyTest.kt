package com.vanwaaij.dunlin.playback

import android.media.AudioManager
import androidx.media3.common.Player
import com.vanwaaij.dunlin.domain.PlaybackStatus
import com.vanwaaij.dunlin.domain.PlayerState
import com.vanwaaij.dunlin.domain.QueueItem
import com.vanwaaij.dunlin.domain.RepeatMode
import com.vanwaaij.dunlin.domain.ShuffleMode
import com.vanwaaij.dunlin.domain.Track
import com.vanwaaij.dunlin.domain.TrackId
import com.vanwaaij.dunlin.domain.AlbumId
import com.vanwaaij.dunlin.domain.ArtistId
import com.vanwaaij.dunlin.domain.Quality
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The pure parts of the playback layer: the transport mapping, the audio-focus state
 * machine, the becoming-noisy rule and the fade ramp. None of them needs a device, and all
 * of them are the kind of code that fails silently on one.
 */
class PlaybackPolicyTest {

    private fun track(id: String) = Track(
        id = TrackId(id),
        title = "Track $id",
        artistName = "Artist",
        artistId = ArtistId("ar1"),
        albumTitle = "Album",
        albumId = AlbumId("al1"),
        durationMs = 200_000,
        quality = Quality.Lossless,
    )

    // ---- transport mapping ----

    @Test
    fun `repeat modes map both ways`() {
        RepeatMode.entries.forEach { mode ->
            assertEquals(mode, TransportMapping.repeatFrom(TransportMapping.repeatTo(mode)))
        }
        assertEquals(Player.REPEAT_MODE_ALL, TransportMapping.repeatTo(RepeatMode.All))
    }

    @Test
    fun `media3's one shuffle boolean does not destroy a run-keeping mode`() {
        assertTrue(TransportMapping.shuffleTo(ShuffleMode.KeepAlbumRuns))
        assertFalse(TransportMapping.shuffleTo(ShuffleMode.Off))
        assertEquals(
            ShuffleMode.KeepAlbumRuns,
            TransportMapping.shuffleFrom(enabled = true, current = ShuffleMode.KeepAlbumRuns),
        )
        assertEquals(ShuffleMode.On, TransportMapping.shuffleFrom(enabled = true, current = ShuffleMode.Off))
        assertEquals(
            ShuffleMode.Off,
            TransportMapping.shuffleFrom(enabled = false, current = ShuffleMode.KeepArtistRuns),
        )
    }

    @Test
    fun `STATE_IDLE only when there is nothing loaded`() {
        assertEquals(Player.STATE_IDLE, TransportMapping.playbackState(PlaybackStatus.Idle, hasItem = false))
        assertEquals(Player.STATE_READY, TransportMapping.playbackState(PlaybackStatus.Paused, hasItem = true))
        assertEquals(Player.STATE_READY, TransportMapping.playbackState(PlaybackStatus.Playing, hasItem = true))
        assertEquals(
            Player.STATE_BUFFERING,
            TransportMapping.playbackState(PlaybackStatus.Buffering, hasItem = true),
        )
    }

    @Test
    fun `playWhenReady is only true while playing`() {
        assertTrue(TransportMapping.playWhenReady(PlaybackStatus.Playing))
        assertFalse(TransportMapping.playWhenReady(PlaybackStatus.Paused))
        assertFalse(TransportMapping.playWhenReady(PlaybackStatus.Idle))
    }

    // ---- the queue the car sees ----

    @Test
    fun `the published queue is current, then the user queue, then the context`() {
        val state = PlayerState(
            status = PlaybackStatus.Playing,
            current = track("t1"),
            userQueue = listOf(QueueItem("user-1", track("t2"))),
            contextQueue = listOf(QueueItem("ctx-1", track("t3")), QueueItem("ctx-2", track("t4"))),
        )
        assertEquals(listOf("t1", "t2", "t3", "t4"), LivePlaylist.trackIds(state))
    }

    @Test
    fun `nothing playing publishes an empty queue`() {
        assertEquals(emptyList<String>(), LivePlaylist.trackIds(PlayerState()))
    }

    // ---- audio focus ----

    @Test
    fun `a permanent loss pauses and does not come back`() {
        val action = FocusPolicy.actionFor(AudioManager.AUDIOFOCUS_LOSS, isPlaying = true, pausedForTransientLoss = false)
        assertEquals(FocusAction.Pause(resumeWhenRegained = false), action)
    }

    @Test
    fun `a transient loss pauses and comes back on gain`() {
        val lost = FocusPolicy.actionFor(
            AudioManager.AUDIOFOCUS_LOSS_TRANSIENT,
            isPlaying = true,
            pausedForTransientLoss = false,
        )
        assertEquals(FocusAction.Pause(resumeWhenRegained = true), lost)
        val regained = FocusPolicy.actionFor(
            AudioManager.AUDIOFOCUS_GAIN,
            isPlaying = false,
            pausedForTransientLoss = true,
        )
        assertEquals(FocusAction.Regain(resume = true), regained)
    }

    @Test
    fun `gain after a permanent loss does not start playing by itself`() {
        val regained = FocusPolicy.actionFor(
            AudioManager.AUDIOFOCUS_GAIN,
            isPlaying = false,
            pausedForTransientLoss = false,
        )
        assertEquals(FocusAction.Regain(resume = false), regained)
    }

    @Test
    fun `a duckable loss ducks rather than pausing`() {
        val action = FocusPolicy.actionFor(
            AudioManager.AUDIOFOCUS_LOSS_TRANSIENT_CAN_DUCK,
            isPlaying = true,
            pausedForTransientLoss = false,
        )
        assertEquals(FocusAction.Duck, action)
    }

    @Test
    fun `a loss while already paused changes nothing`() {
        listOf(
            AudioManager.AUDIOFOCUS_LOSS,
            AudioManager.AUDIOFOCUS_LOSS_TRANSIENT,
            AudioManager.AUDIOFOCUS_LOSS_TRANSIENT_CAN_DUCK,
        ).forEach { change ->
            assertEquals(
                FocusAction.Nothing,
                FocusPolicy.actionFor(change, isPlaying = false, pausedForTransientLoss = false),
            )
        }
    }

    // ---- becoming noisy ----

    @Test
    fun `headphones out pauses, the car does not`() {
        assertTrue(NoisyPolicy.shouldPause(androidAutoConnected = false, outputIsAutomotiveBus = false))
        assertFalse(NoisyPolicy.shouldPause(androidAutoConnected = true, outputIsAutomotiveBus = false))
        assertFalse(NoisyPolicy.shouldPause(androidAutoConnected = false, outputIsAutomotiveBus = true))
    }

    // ---- fade-in ----

    @Test
    fun `no fade means no steps`() {
        assertEquals(emptyList<Float>(), FadeRamp.steps(0, 0.8f))
        assertEquals(emptyList<Float>(), FadeRamp.steps(5, 0f))
    }

    @Test
    fun `a fade rises and ends exactly at the target volume`() {
        val steps = FadeRamp.steps(2, 0.8f)
        assertEquals((2000 / FadeRamp.STEP_MS).toInt(), steps.size)
        assertEquals(0.8f, steps.last(), 0.0001f)
        assertTrue(steps.first() < steps.last())
        assertEquals(steps, steps.sorted())
    }
}
