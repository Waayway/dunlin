package com.vanwaaij.dunlin.playback

import com.vanwaaij.dunlin.domain.AlbumId
import com.vanwaaij.dunlin.domain.ArtistId
import com.vanwaaij.dunlin.domain.PlaybackStatus
import com.vanwaaij.dunlin.domain.PlayerState
import com.vanwaaij.dunlin.domain.Quality
import com.vanwaaij.dunlin.domain.QueueItem
import com.vanwaaij.dunlin.domain.Track
import com.vanwaaij.dunlin.domain.TrackId
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The decision and the state machine that keep `PlaybackService` alive while music plays.
 * This is the test for the bug the owner reported: nothing used to start the service.
 */
class PlaybackSessionLinkTest {

    private class FakeConnector(private val succeeds: Boolean = true) : SessionConnector {
        var starts = 0
        var connects = 0
        var releases = 0

        override fun startService() {
            starts++
        }

        override suspend fun connect(): Boolean {
            connects++
            return succeeds
        }

        override fun release() {
            releases++
        }
    }

    private val track = Track(
        id = TrackId("t1"),
        title = "Blue Hour",
        artistName = "Artist",
        artistId = ArtistId("ar1"),
        albumTitle = "Album",
        albumId = AlbumId("al1"),
        durationMs = 200_000,
        quality = Quality.Lossless,
    )

    private fun playing() = PlayerState(status = PlaybackStatus.Playing, current = track)
    private fun paused() = PlayerState(status = PlaybackStatus.Paused, current = track)
    private fun idle() = PlayerState()

    @Test
    fun `playing needs the service, idle needs nothing, paused with a track holds`() {
        assertEquals(SessionNeed.Playing, ServiceDecisions.needFor(playing()))
        assertEquals(SessionNeed.Nothing, ServiceDecisions.needFor(idle()))
        assertEquals(SessionNeed.Holding, ServiceDecisions.needFor(paused()))
    }

    @Test
    fun `buffering counts as playing`() {
        val buffering = PlayerState(status = PlaybackStatus.Buffering, current = track)
        assertEquals(SessionNeed.Playing, ServiceDecisions.needFor(buffering))
    }

    @Test
    fun `an idle player with a queue still holds the session`() {
        val queued = PlayerState(
            status = PlaybackStatus.Idle,
            contextQueue = listOf(QueueItem(entryId = "c:0", track = track)),
        )
        assertEquals(SessionNeed.Holding, ServiceDecisions.needFor(queued))
    }

    @Test
    fun `only playing starts the service and only nothing releases the controller`() {
        assertTrue(ServiceDecisions.startsService(SessionNeed.Playing))
        assertTrue(!ServiceDecisions.startsService(SessionNeed.Holding))
        assertTrue(!ServiceDecisions.startsService(SessionNeed.Nothing))
        assertTrue(ServiceDecisions.releasesController(SessionNeed.Nothing))
        assertTrue(!ServiceDecisions.releasesController(SessionNeed.Holding))
    }

    @Test
    fun `the first play starts the service and connects a controller`() = runTest {
        val connector = FakeConnector()
        val link = PlaybackSessionLink(connector)
        link.onNeed(SessionNeed.Playing)
        assertEquals(1, connector.starts)
        assertEquals(1, connector.connects)
        assertEquals(ControllerPhase.Connected, link.phase)
        assertEquals("connected", link.describe())
    }

    @Test
    fun `a second play does not start a second service or a second controller`() = runTest {
        val connector = FakeConnector()
        val link = PlaybackSessionLink(connector)
        link.onNeed(SessionNeed.Playing)
        link.onNeed(SessionNeed.Holding)
        link.onNeed(SessionNeed.Playing)
        assertEquals(1, connector.starts)
        assertEquals(1, connector.connects)
        assertEquals(1, link.serviceStarts)
    }

    @Test
    fun `a paused queue keeps the controller — it is what the car resumes from`() = runTest {
        val connector = FakeConnector()
        val link = PlaybackSessionLink(connector)
        link.onNeed(SessionNeed.Playing)
        link.onNeed(SessionNeed.Holding)
        assertEquals(0, connector.releases)
        assertEquals(ControllerPhase.Connected, link.phase)
    }

    @Test
    fun `an empty idle player releases the controller`() = runTest {
        val connector = FakeConnector()
        val link = PlaybackSessionLink(connector)
        link.onNeed(SessionNeed.Playing)
        link.onNeed(SessionNeed.Nothing)
        assertEquals(1, connector.releases)
        assertEquals(ControllerPhase.Idle, link.phase)
        assertEquals("released", link.describe())
    }

    @Test
    fun `releasing twice releases once`() = runTest {
        val connector = FakeConnector()
        val link = PlaybackSessionLink(connector)
        link.onNeed(SessionNeed.Playing)
        link.onNeed(SessionNeed.Nothing)
        link.onNeed(SessionNeed.Nothing)
        assertEquals(1, connector.releases)
    }

    @Test
    fun `a failed connect goes back to idle so the next play tries again`() = runTest {
        val connector = FakeConnector(succeeds = false)
        val link = PlaybackSessionLink(connector)
        link.onNeed(SessionNeed.Playing)
        assertEquals(ControllerPhase.Idle, link.phase)
        link.onNeed(SessionNeed.Playing)
        assertEquals(2, connector.connects)
        assertEquals(2, connector.starts)
    }

    @Test
    fun `nothing is connected before the first play`() = runTest {
        val connector = FakeConnector()
        val link = PlaybackSessionLink(connector)
        link.onNeed(SessionNeed.Holding)
        link.onNeed(SessionNeed.Nothing)
        assertEquals(0, connector.starts)
        assertEquals(0, connector.connects)
        assertEquals(0, connector.releases)
        assertEquals("not connected", link.describe())
    }

    @Test
    fun `shutdown releases a connected controller`() = runTest {
        val connector = FakeConnector()
        val link = PlaybackSessionLink(connector)
        link.onNeed(SessionNeed.Playing)
        link.shutdown()
        assertEquals(1, connector.releases)
        assertEquals(ControllerPhase.Idle, link.phase)
    }
}
