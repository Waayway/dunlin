package com.vanwaaij.dunlin.resume

import com.vanwaaij.dunlin.backend.rust.FakeCore
import com.vanwaaij.dunlin.backend.rust.FfiFixtures
import com.vanwaaij.dunlin.backend.rust.RustBackend
import com.vanwaaij.dunlin.domain.PlaySource
import com.vanwaaij.dunlin.domain.RepeatMode
import com.vanwaaij.dunlin.domain.ShuffleMode
import com.vanwaaij.dunlin.playback.PlaybackEnvironment
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.dunlin_ffi.LoginStatus as FfiLoginStatus

/**
 * The resume round trip against the **Rust** backend, which is where it could have gone
 * wrong: the core's queue entry ids are *slots* (`"u:0"`, `"c:3"`) that only mean anything
 * against the snapshot they came from. Persisting one and handing it back to a fresh core
 * would resume the wrong track, or nothing at all.
 *
 * So this test asserts the two halves of the fix, over a snapshot that really carries both
 * kinds of id: nothing but **stable track ids** is written down, and restoring re-queues
 * those ids through `Backend.play(PlaySource.Tracks(...))` plus a seek.
 *
 * Phase 9d's `ResumeControllerTest` does the same round trip over the Kotlin fake
 * (`storedFromPlaying` → a second `FakeBackend`); this is its twin one layer down.
 */
class ResumeAgainstRustTest {

    private val now = 10_000_000L

    /** Unconfined, so `playerState` has the core's snapshot the moment it is asked. */
    private val scope = CoroutineScope(Dispatchers.Unconfined + Job())

    private class SignedInCore : FakeCore() {
        override fun loginStatus(): FfiLoginStatus = FfiLoginStatus.LoggedIn("the owner")
    }

    private class Permissive : PlaybackEnvironment {
        override fun requestAudioFocus() = true
        override fun abandonAudioFocus() = Unit
        override fun isInCall() = false
    }

    private class MemoryStore(var session: ResumeSession? = null) : ResumeStore {
        override suspend fun read() = session
        override suspend fun write(session: ResumeSession) {
            this.session = session
        }

        override suspend fun writePosition(positionMs: Long, atEpochMs: Long) {
            session = session?.copy(positionMs = positionMs, lastPlayedAtEpochMs = atEpochMs)
        }

        override suspend fun clear() {
            session = null
        }
    }

    @Test
    fun `a snapshot of the real core stores track ids, never queue slots`() = runTest {
        val core = SignedInCore()
        val backend = RustBackend(core, scope)
        backend.play(PlaySource.Album(com.vanwaaij.dunlin.domain.AlbumId("al1")))

        val session = requireNotNull(ResumeSnapshot.of(backend.playerState.first(), now))

        // The fixture snapshot's ids are t1 (current), t2 (user queue) and t3 (context),
        // and its entry ids are "u:0" and "c:3".
        assertEquals(listOf("t1", "t2", "t3"), session.queue.map { it.trackId })
        assertEquals(0, session.currentIndex)
        assertEquals(12_000L, session.positionMs)
        val onDisk = ResumeCodec.encode(session)
        assertFalse("a queue slot on disk is a wrong track tomorrow", onDisk.contains("u:0"))
        assertFalse(onDisk.contains("c:3"))
        // And the file really round-trips through the codec unchanged.
        assertEquals(session, ResumeCodec.decode(onDisk))
    }

    @Test
    fun `a new core resumes the same queue, index and position`() = runTest {
        val first = SignedInCore()
        val backend = RustBackend(first, scope)
        backend.setShuffle(ShuffleMode.Tracks)
        val session = requireNotNull(ResumeSnapshot.of(backend.playerState.first(), now - 60_000))
        val store = MemoryStore(ResumeCodec.decode(ResumeCodec.encode(session)))

        // Process death: a different core object, exactly as a cold start gives.
        val second = SignedInCore()
        val restarted = RustBackend(second, scope)
        val controller = ResumeController(
            backend = restarted,
            store = store,
            settings = { ResumeSettings() },
            environment = Permissive(),
            resumeLog = ResumeLog(file = null, io = Dispatchers.Unconfined),
            clock = { now },
        )

        val outcome = controller.resume(requestedBy = "test")

        assertTrue(outcome.decision.toString(), outcome.decision is ResumeDecision.Play)
        val played = requireNotNull(second.played) as uniffi.dunlin_ffi.PlaySource.Tracks
        assertEquals(listOf("t1", "t2", "t3"), played.ids)
        assertEquals("t1", played.startAt)
        assertTrue(second.calls.contains("seek:12000"))
        // The modes go on before the queue is loaded: the core orders a queue by the
        // shuffle mode in force when it loads it.
        val shuffleAt = second.calls.indexOfFirst { it.startsWith("setShuffle") }
        val repeatAt = second.calls.indexOfFirst { it.startsWith("setRepeat") }
        val playAt = second.calls.indexOf("play")
        assertTrue("$shuffleAt/$repeatAt before $playAt", shuffleAt in 0 until playAt && repeatAt in 0 until playAt)
    }

    @Test
    fun `a signed-out core resumes nothing and says to sign in`() = runTest {
        val core = FakeCore() // loginStatus() is LoggedOut
        val backend = RustBackend(core, scope)
        val session = requireNotNull(ResumeSnapshot.of(backend.playerState.first(), now - 60_000))
        val store = MemoryStore(session)
        val controller = ResumeController(
            backend = backend,
            store = store,
            settings = { ResumeSettings() },
            environment = Permissive(),
            resumeLog = ResumeLog(file = null, io = Dispatchers.Unconfined),
            clock = { now },
        )

        val outcome = controller.resume(requestedBy = "test")

        assertFalse(outcome.decision is ResumeDecision.Play)
        assertEquals(ResumePolicy.NOT_SIGNED_IN, outcome.decision.reason)
        assertFalse("nothing was queued", core.calls.contains("play"))
    }

    @Test
    fun `the stored modes survive the trip`() = runTest {
        val core = SignedInCore()
        core.snapshot = FfiFixtures.snapshot(error = null)
        val backend = RustBackend(core, scope)
        val session = requireNotNull(ResumeSnapshot.of(backend.playerState.first(), now))

        val decoded = requireNotNull(ResumeCodec.decode(ResumeCodec.encode(session)))

        assertEquals(ShuffleMode.AlbumRuns, decoded.shuffle)
        assertEquals(RepeatMode.All, decoded.repeat)
    }
}
