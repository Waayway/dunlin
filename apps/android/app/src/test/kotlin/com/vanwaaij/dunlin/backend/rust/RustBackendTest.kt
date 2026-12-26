package com.vanwaaij.dunlin.backend.rust

import com.vanwaaij.dunlin.backend.BackendResult
import com.vanwaaij.dunlin.domain.AlbumId
import com.vanwaaij.dunlin.domain.PlaySource
import com.vanwaaij.dunlin.domain.PlaylistId
import com.vanwaaij.dunlin.domain.ShuffleMode
import com.vanwaaij.dunlin.domain.SleepTimer
import com.vanwaaij.dunlin.domain.TrackId
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.dunlin_ffi.DunlinException

/** [RustBackend] over [FakeCore]: the adapter end to end, with no native library. */
class RustBackendTest {

    // Unconfined, so `stateIn(Eagerly)` has really subscribed by the time the constructor
    // returns and a listener push lands synchronously. With a dispatcher of its own the
    // test would be racing the sharing coroutine.
    private val scope = CoroutineScope(Dispatchers.Unconfined + Job())

    private fun backend(core: FakeCore) = RustBackend(core, scope)

    private fun <T> ok(result: BackendResult<T>): T {
        assertTrue("expected Ok, got $result", result is BackendResult.Ok)
        return (result as BackendResult.Ok).value
    }

    @Test
    fun `a typed error becomes Failed with the core's own message, and nothing throws`() = runTest {
        val core = FakeCore(failWith = DunlinException.NotSignedIn("Sign in to TIDAL first"))
        val backend = backend(core)
        val result = backend.home()
        assertEquals(BackendResult.Failed("Sign in to TIDAL first"), result)
        // Every other kind of call takes the same path.
        assertTrue(backend.play(PlaySource.Album(AlbumId("al1"))) is BackendResult.Failed)
        assertTrue(backend.library() is BackendResult.Failed)
        assertTrue(backend.lyrics(TrackId("t1")) is BackendResult.Failed)
    }

    @Test
    fun `the AI refusal keeps its own message, which is what the D4 snackbar shows`() = runTest {
        val message = "AI tracks are off: turn on to play “Tape Hiss”"
        val core = FakeCore(failWith = DunlinException.AiTrackBlocked(message))
        assertEquals(
            BackendResult.Failed(message),
            backend(core).play(PlaySource.SingleTrack(TrackId("t9"))),
        )
    }

    @Test
    fun `an unexpected throwable is caught too, and recorded for Diagnostics`() = runTest {
        val core = object : FakeCore() {
            override suspend fun home(): uniffi.dunlin_ffi.HomeFeed = throw UnsatisfiedLinkError("no libdunlin_ffi")
        }
        val result = backend(core).home()
        assertTrue(result is BackendResult.Failed)
        assertTrue((result as BackendResult.Failed).message.contains("UnsatisfiedLinkError"))
        assertNotNull(RustDiagnostics.lastError())
    }

    @Test
    fun `home comes back mapped, mixed shelf and all`() = runTest {
        val feed = ok(backend(FakeCore()).home())
        assertEquals(1, feed.shelves.size)
        assertEquals(3, feed.shelves.first().items.size)
    }

    @Test
    fun `the heart is filled from the library snapshot, because the core does not send it`() = runTest {
        val core = FakeCore()
        val backend = backend(core)
        // Before any library call the core's answer is taken as it is: no favourite.
        assertEquals(false, ok(backend.album(AlbumId("al1"))).tracks.first().isFavorite)
        // t1 is the one favourite in the fixture library.
        ok(backend.library())
        assertTrue(ok(backend.album(AlbumId("al1"))).tracks.first().isFavorite)
    }

    @Test
    fun `setFavorite is believed immediately, before the next library load`() = runTest {
        val core = FakeCore()
        val backend = backend(core)
        ok(backend.library())
        ok(backend.setFavorite(TrackId("t1"), favorite = false))
        assertEquals(false, ok(backend.album(AlbumId("al1"))).tracks.first().isFavorite)
        assertEquals(false, core.favorites["t1"])
    }

    @Test
    fun `playerState emits once without waiting for a push`() = runTest {
        val core = FakeCore()
        val backend = backend(core)
        val state = backend.playerState.first()
        assertEquals(12_000L, state.positionMs)
        assertEquals(199_000L, state.durationMs)
        assertTrue("the adapter must subscribe", core.calls.contains("subscribe"))
    }

    @Test
    fun `a push from the core's pump thread reaches the flow, mapped`() = runTest {
        val core = FakeCore()
        val backend = backend(core)
        val listener = core.listener
        assertNotNull("subscribe must have happened eagerly", listener)
        listener?.onState(FfiFixtures.snapshot().also { it.positionMs = 77_000uL })
        val state = backend.playerState.first()
        assertEquals(77_000L, state.positionMs)
        assertEquals("the stream stalled", state.error)
    }

    @Test
    fun `playerState carries the source the adapter last played`() = runTest {
        val core = FakeCore()
        val backend = backend(core)
        val source = PlaySource.Album(AlbumId("al1"))
        ok(backend.play(source))
        assertEquals(uniffi.dunlin_ffi.PlaySource.Album("al1", null), core.played)
        // It lands on the *next* snapshot, which is how the real core behaves: loading a
        // queue is what makes it push. Nothing re-maps the frame that was already shared.
        core.listener?.onState(FfiFixtures.snapshot())
        assertEquals(source, backend.playerState.first().contextSource)
    }

    @Test
    fun `the transport calls reach the core with the widths it wants`() = runTest {
        val core = FakeCore()
        val backend = backend(core)
        ok(backend.seek(4_200))
        // A negative seek would be a huge ULong; it is clamped before it crosses.
        ok(backend.seek(-1))
        ok(backend.setShuffle(ShuffleMode.AlbumRuns))
        ok(backend.setSleepTimer(SleepTimer.After(15)))
        ok(backend.setVolumePosition(2f))
        ok(backend.enqueue(listOf(TrackId("t1"), TrackId("t2"))))
        ok(backend.enqueueNext(listOf(TrackId("t3"))))
        assertTrue(core.calls.contains("seek:4200"))
        assertTrue(core.calls.contains("seek:0"))
        assertTrue(core.calls.contains("setShuffle:ALBUM_RUNS"))
        assertTrue(core.calls.contains("setSleepTimer:After(minutes=15)"))
        assertTrue(core.calls.contains("setVolumePosition:1.0"))
        assertTrue(core.calls.contains("enqueue:t1,t2"))
        assertTrue(core.calls.contains("enqueueNext:t3"))
    }

    @Test
    fun `add to playlist reaches the core with the playlist and the tracks`() = runTest {
        val core = FakeCore()
        val backend = backend(core)
        ok(backend.addTracksToPlaylist(PlaylistId("p1"), listOf(TrackId("t1"), TrackId("t2"))))
        assertTrue(core.calls.contains("addTracksToPlaylist:p1:t1,t2"))
    }

    @Test
    fun `the login members all reach the core`() = runTest {
        val core = FakeCore()
        val backend = backend(core)
        ok(backend.restoreSession())
        ok(backend.startDeviceLogin())
        ok(backend.pollDeviceLogin())
        ok(backend.startLogin())
        ok(backend.finishLogin("dunlin://auth?code=x"))
        ok(backend.logout())
        assertEquals(
            listOf(
                "restoreSession",
                "startDeviceLogin",
                "pollDeviceLogin",
                "startLogin",
                "finishLogin:dunlin://auth?code=x",
                "logout",
            ),
            // The eager `subscribe` of `playerState` is not one of these six.
            core.calls.filterNot { it == "subscribe" },
        )
        assertEquals(com.vanwaaij.dunlin.domain.LoginStatus.LoggedOut, backend.loginStatus())
    }

    @Test
    fun `the audio-cache setting and its usage reach the core, converted`() = runTest {
        val core = FakeCore()
        val backend = backend(core)
        ok(
            backend.setAudioCache(
                com.vanwaaij.dunlin.domain.AudioCacheSettings(
                    enabled = true,
                    limit = com.vanwaaij.dunlin.domain.AudioCacheLimit.TenGb,
                ),
            ),
        )
        assertTrue(core.calls.any { it.startsWith("setAudioCache:") })
        // FakeCore answers a fixed, disabled setting and all-zero usage — proving the
        // widths (ULong -> Long) and the enum convert without throwing is the point.
        assertEquals(
            com.vanwaaij.dunlin.domain.AudioCacheSettings(
                enabled = false,
                limit = com.vanwaaij.dunlin.domain.AudioCacheLimit.FiveGb,
            ),
            backend.audioCache(),
        )
        assertEquals(com.vanwaaij.dunlin.domain.AudioCacheUsage(), backend.audioCacheUsage())
        ok(backend.clearAudioCache())
        assertTrue(core.calls.contains("clearAudioCache"))
    }

    @Test
    fun `the autoplay setting reaches the core`() = runTest {
        val core = FakeCore()
        val backend = backend(core)
        ok(backend.setAutoplay(false))
        assertTrue(core.calls.any { it == "setAutoplay:false" })
        // FakeCore answers a fixed `true` — proving the bool crosses without throwing is
        // the point, same reasoning as the audio-cache case above.
        assertTrue(backend.autoplay())
    }

    @Test
    fun `the quality setting reaches the core, converted (F-2)`() = runTest {
        val core = FakeCore()
        val backend = backend(core)
        ok(backend.setQuality(com.vanwaaij.dunlin.domain.Quality.Lossless))
        assertTrue(core.calls.any { it == "setQuality:LOSSLESS" })
        // FakeCore answers a fixed HI_RES — proving the enum converts without throwing is
        // the point, same reasoning as the autoplay case above.
        assertEquals(com.vanwaaij.dunlin.domain.Quality.HiRes, backend.quality())
    }

    @Test
    fun `the crossfade setting reaches the core, as whole seconds (F-24)`() = runTest {
        val core = FakeCore()
        val backend = backend(core)
        ok(backend.setCrossfadeSecs(6))
        assertTrue(core.calls.any { it == "setCrossfadeSecs:6" })
        assertEquals(6, backend.crossfadeSecs())
    }

    @Test
    fun `playback speed reaches the core (F-24)`() = runTest {
        val core = FakeCore()
        val backend = backend(core)
        ok(backend.setSpeed(1.25f))
        assertTrue(core.calls.any { it == "setSpeed:1.25" })
    }
}
