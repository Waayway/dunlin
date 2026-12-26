package com.vanwaaij.dunlin.backend.fake

import com.vanwaaij.dunlin.backend.BackendResult
import com.vanwaaij.dunlin.domain.AudioCacheLimit
import com.vanwaaij.dunlin.domain.AudioCacheSettings
import com.vanwaaij.dunlin.domain.AudioCacheUsage
import com.vanwaaij.dunlin.domain.HomeFeed
import com.vanwaaij.dunlin.domain.HomeItem
import com.vanwaaij.dunlin.domain.PlaySource
import com.vanwaaij.dunlin.domain.PlaybackStatus
import com.vanwaaij.dunlin.domain.PlaylistId
import com.vanwaaij.dunlin.domain.SleepTimer
import com.vanwaaij.dunlin.domain.TrackId
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test

class FakeBackendTest {

    private fun backend(allowAi: Boolean = false, seed: Long = FakeBackend.DEFAULT_SEED) =
        FakeBackend(seed = seed, allowAiTracks = allowAi)

    private fun <T> ok(result: BackendResult<T>): T {
        assertTrue("expected Ok, got $result", result is BackendResult.Ok)
        return (result as BackendResult.Ok).value
    }

    /** The first album on the first shelf, now that a shelf holds mixed [HomeItem]s. */
    private fun albumId(feed: HomeFeed) = feed.shelves
        .flatMap { it.items }
        .filterIsInstance<HomeItem.AlbumItem>()
        .first()
        .album
        .id

    @Test
    fun `the same seed gives the same catalogue`() {
        val a = FixtureCatalogue(seed = 1234)
        val b = FixtureCatalogue(seed = 1234)
        assertEquals(a.allTracks, b.allTracks)
        assertEquals(a.albums, b.albums)
        assertEquals(a.playlists, b.playlists)
    }

    @Test
    fun `a different seed changes the generated values but not the shape`() {
        val a = FixtureCatalogue(seed = 1)
        val b = FixtureCatalogue(seed = 2)
        assertEquals(a.allTracks.size, b.allTracks.size)
        assertEquals(a.albums.map { it.title }, b.albums.map { it.title })
        assertFalse(a.allTracks.map { it.durationMs } == b.allTracks.map { it.durationMs })
    }

    @Test
    fun `the fixture catalogue contains AI-tagged and human tracks`() {
        val catalogue = FixtureCatalogue(seed = FakeBackend.DEFAULT_SEED)
        assertTrue(catalogue.allTracks.any { it.isAiGenerated })
        assertTrue(catalogue.allTracks.any { !it.isAiGenerated })
    }

    @Test
    fun `home drops the all-AI album while the filter is on, and brings it back when off`() {
        runTest {
            val filtered = backend(allowAi = false)
            val shownTitles = ok(filtered.home()).shelves.flatMap { it.items }.filterIsInstance<HomeItem.AlbumItem>().map { it.album.title }.toSet()
            assertFalse(shownTitles.contains("Synthetic Dawn"))

            val allowed = backend(allowAi = true)
            val allTitles = ok(allowed.home()).shelves.flatMap { it.items }.filterIsInstance<HomeItem.AlbumItem>().map { it.album.title }.toSet()
            assertTrue(allTitles.contains("Synthetic Dawn"))
        }
    }

    @Test
    fun `an exact-title search finds an AI track even with the filter on`() {
        runTest {
            val catalogue = FixtureCatalogue(seed = FakeBackend.DEFAULT_SEED)
            val aiTrack = catalogue.allTracks.first { it.isAiGenerated }
            val results = ok(backend(allowAi = false).search(aiTrack.title))
            assertTrue(results.tracks.any { it.id == aiTrack.id })
        }
    }

    @Test
    fun `playing an all-AI album fails with the AI message while the filter is on`() {
        runTest {
            val catalogue = FixtureCatalogue(seed = FakeBackend.DEFAULT_SEED)
            val aiAlbum = catalogue.albums.first { it.title == "Synthetic Dawn" }
            val result = backend(allowAi = false).play(PlaySource.Album(aiAlbum.id))
            assertEquals(
                BackendResult.Failed("AI tracks are off: turn on to play"),
                result,
            )
        }
    }

    @Test
    fun `play puts the first track on and the rest in the context queue`() {
        runTest {
            val fake = backend()
            val album = ok(fake.album(albumId(ok(fake.home()))))
            assertTrue(fake.play(PlaySource.Album(album.album.id)) is BackendResult.Ok)
            val state = fake.playerState.first()
            assertEquals(PlaybackStatus.Playing, state.status)
            assertNotNull(state.current)
            assertEquals(album.album.title, state.contextLabel)
            assertTrue(state.contextQueue.isNotEmpty())
        }
    }

    @Test
    fun `the simulated clock advances the position and moves to the next track`() {
        runTest {
            val fake = backend()
            val album = ok(fake.album(albumId(ok(fake.home()))))
            fake.play(PlaySource.Album(album.album.id))
            val first = fake.playerState.first().current
            fake.tick(5_000)
            assertEquals(5_000L, fake.playerState.first().positionMs)
            // Run past the end of the track; the queue must have moved on.
            fake.tick(fake.playerState.first().durationMs)
            val after = fake.playerState.first()
            assertEquals(0L, after.positionMs)
            assertFalse(after.current?.id == first?.id)
        }
    }

    /** D26: a queue that runs out (repeat off, nothing more to advance to) must go back
     * to the empty state, not keep showing the track that just finished. */
    @Test
    fun `a queue that runs out with repeat off goes back to the empty state`() {
        runTest {
            val fake = backend()
            val album = ok(fake.album(albumId(ok(fake.home()))))
            fake.play(PlaySource.Album(album.album.id))
            val trackCount = 1 + fake.playerState.first().contextQueue.size

            repeat(trackCount) {
                fake.tick(fake.playerState.first().durationMs.coerceAtLeast(1))
            }

            val state = fake.playerState.first()
            assertEquals(PlaybackStatus.Idle, state.status)
            assertEquals(null, state.current)
            assertEquals(0L, state.positionMs)
            assertTrue(state.contextQueue.isEmpty())
        }
    }

    /** D26: signing out must not leave the player going on playing, or showing, the
     * track from the account that just left. */
    @Test
    fun `signing out stops and clears whatever was playing`() {
        runTest {
            val fake = backend()
            val album = ok(fake.album(albumId(ok(fake.home()))))
            fake.play(PlaySource.Album(album.album.id))
            assertNotNull(fake.playerState.first().current)

            ok(fake.logout())

            val state = fake.playerState.first()
            assertEquals(null, state.current)
            assertEquals(PlaybackStatus.Idle, state.status)
            assertTrue(state.contextQueue.isEmpty())
        }
    }

    @Test
    fun `an armed sleep timer pauses playback when it runs out`() {
        runTest {
            val fake = backend()
            val album = ok(fake.album(albumId(ok(fake.home()))))
            fake.play(PlaySource.Album(album.album.id))
            fake.setSleepTimer(SleepTimer.After(5))
            fake.tick(4 * 60_000)
            assertEquals(PlaybackStatus.Playing, fake.playerState.first().status)
            fake.tick(60_000)
            val state = fake.playerState.first()
            assertEquals(PlaybackStatus.Paused, state.status)
            assertEquals(SleepTimer.Off, state.sleepTimer)
        }
    }

    @Test
    fun `enqueue refuses an AI track while the filter is on`() {
        runTest {
            val catalogue = FixtureCatalogue(seed = FakeBackend.DEFAULT_SEED)
            val aiTrack = catalogue.allTracks.first { it.isAiGenerated }
            val fake = backend(allowAi = false)
            assertTrue(fake.enqueue(listOf(aiTrack.id)) is BackendResult.Failed)
            assertTrue(fake.enqueue(listOf(aiTrack.id, catalogue.allTracks.first { !it.isAiGenerated }.id))
                is BackendResult.Ok)
            assertEquals(1, fake.playerState.first().userQueue.size)
        }
    }

    @Test
    fun `turning the filter off clears AI tracks out of the live queue`() {
        runTest {
            val catalogue = FixtureCatalogue(seed = FakeBackend.DEFAULT_SEED)
            val aiTrack = catalogue.allTracks.first { it.isAiGenerated }
            val fake = backend(allowAi = true)
            assertTrue(fake.enqueue(listOf(aiTrack.id)) is BackendResult.Ok)
            assertEquals(1, fake.playerState.first().userQueue.size)
            fake.setAllowAiTracks(false)
            assertEquals(0, fake.playerState.first().userQueue.size)
        }
    }

    @Test
    fun `enqueueNext lands ahead of whatever enqueue already queued`() {
        runTest {
            val catalogue = FixtureCatalogue(seed = FakeBackend.DEFAULT_SEED)
            val fake = backend()
            val playable = catalogue.allTracks.filter { !it.isAiGenerated }
            val first = playable[0]
            val second = playable[1]
            assertTrue(fake.enqueue(listOf(first.id)) is BackendResult.Ok)
            assertTrue(fake.enqueueNext(listOf(second.id)) is BackendResult.Ok)
            val queue = fake.playerState.first().userQueue
            assertEquals(second.id, queue[0].track.id)
            assertEquals(first.id, queue[1].track.id)
        }
    }

    @Test
    fun `enqueueNext refuses an AI track while the filter is on`() {
        runTest {
            val catalogue = FixtureCatalogue(seed = FakeBackend.DEFAULT_SEED)
            val aiTrack = catalogue.allTracks.first { it.isAiGenerated }
            val fake = backend(allowAi = false)
            assertTrue(fake.enqueueNext(listOf(aiTrack.id)) is BackendResult.Failed)
        }
    }

    @Test
    fun `add to playlist grows the fixture playlists own track count`() {
        runTest {
            val catalogue = FixtureCatalogue(seed = FakeBackend.DEFAULT_SEED)
            val fake = backend()
            val before = ok(fake.library()).playlists.first()
            assertTrue(
                fake.addTracksToPlaylist(before.id, listOf(catalogue.allTracks.first().id)) is BackendResult.Ok,
            )
            val after = ok(fake.library()).playlists.first { it.id == before.id }
            assertEquals(before.trackCount + 1, after.trackCount)
        }
    }

    @Test
    fun `add to playlist fails for an unknown playlist id`() {
        runTest {
            val fake = backend()
            assertTrue(
                fake.addTracksToPlaylist(PlaylistId("nope"), listOf(TrackId("t1"))) is BackendResult.Failed,
            )
        }
    }

    @Test
    fun `an unknown id fails instead of throwing`() {
        runTest {
            val fake = backend()
            assertTrue(fake.lyrics(TrackId("nope")) is BackendResult.Failed)
        }
    }

    @Test
    fun `a backend set to fail reports a message the UI can show`() {
        runTest {
            val fake = FakeBackend(failing = setOf(FakeBackend.Call.Home))
            val result = fake.home()
            assertTrue(result is BackendResult.Failed)
            assertTrue((result as BackendResult.Failed).message.isNotBlank())
        }
    }

    @Test
    fun `the playlist is long enough that the list really is virtualised`() {
        runTest {
            val fake = backend()
            val library = ok(fake.library())
            val detail = ok(fake.playlist(library.playlists.first().id))
            assertEquals(60, detail.tracks.size)
            assertTrue(detail.tracks.all { it.addedAtEpochSecond != null })
        }
    }

    @Test
    fun `the second fixture playlist has no cover so the mosaic fallback is exercised`() {
        runTest {
            val library = ok(backend().library())
            val coverless = library.playlists.first { it.coverUrl == null }
            assertEquals(null, coverless.coverUrl)
        }
    }

    // ---- autoplay (phase 25/D18) ----

    @Test
    fun `autoplay is on by default, and the setting round trips`() = runTest {
        val fake = backend()
        assertTrue(fake.autoplay())

        ok(fake.setAutoplay(false))
        assertEquals(false, fake.autoplay())

        ok(fake.setAutoplay(true))
        assertTrue(fake.autoplay())
    }

    // ---- the local track cache (D17/phase 22b) ----

    @Test
    fun `off by default, and the row state round trips`() = runTest {
        val fake = backend()
        assertEquals(AudioCacheSettings(), fake.audioCache())
        assertEquals(AudioCacheUsage(), fake.audioCacheUsage())

        ok(fake.setAudioCache(AudioCacheSettings(enabled = true, limit = AudioCacheLimit.TenGb)))
        assertEquals(AudioCacheSettings(enabled = true, limit = AudioCacheLimit.TenGb), fake.audioCache())
        // A fixture, not a real download, but non-zero so a walkthrough's Storage row and
        // Diagnostics line are not stuck reading "empty"/"off" the moment it is turned on.
        assertTrue(fake.audioCacheUsage().usageBytes > 0)

        ok(fake.setAudioCache(AudioCacheSettings(enabled = false, limit = AudioCacheLimit.TenGb)))
        assertEquals(AudioCacheUsage(), fake.audioCacheUsage())
    }

    @Test
    fun `clearing the cache, or signing out, zeroes its usage`() = runTest {
        val fake = backend()
        ok(fake.setAudioCache(AudioCacheSettings(enabled = true, limit = AudioCacheLimit.FiveGb)))
        assertTrue(fake.audioCacheUsage().usageBytes > 0)

        ok(fake.clearAudioCache())
        assertEquals(AudioCacheUsage(), fake.audioCacheUsage())

        ok(fake.setAudioCache(AudioCacheSettings(enabled = true, limit = AudioCacheLimit.FiveGb)))
        assertTrue(fake.audioCacheUsage().usageBytes > 0)

        ok(fake.logout())
        assertEquals(AudioCacheUsage(), fake.audioCacheUsage())
    }
}
