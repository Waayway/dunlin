package com.vanwaaij.dunlin.resume

import com.vanwaaij.dunlin.backend.fake.FakeBackend
import com.vanwaaij.dunlin.domain.AlbumId
import com.vanwaaij.dunlin.domain.PlaySource
import com.vanwaaij.dunlin.domain.PlaybackStatus
import com.vanwaaij.dunlin.domain.RepeatMode
import com.vanwaaij.dunlin.domain.ShuffleMode
import com.vanwaaij.dunlin.playback.PlaybackEnvironment
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The whole resume path over the fake backend and a real store, which is as close to "the
 * owner's car asked and something happened" as this host can get: no device, no Android
 * Auto, no audio — but the same objects, in the same order.
 */
class ResumeControllerTest {

    private var now = 10_000_000L

    private class Environment(
        private val focus: Boolean = true,
        private val call: Boolean = false,
    ) : PlaybackEnvironment {
        var focusRequests = 0
        var abandons = 0
        override fun requestAudioFocus(): Boolean {
            focusRequests += 1
            return focus
        }
        override fun abandonAudioFocus() {
            abandons += 1
        }
        override fun isInCall() = call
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

    private fun controller(
        backend: FakeBackend,
        store: ResumeStore,
        settings: ResumeSettings = ResumeSettings(),
        environment: PlaybackEnvironment = Environment(),
        log: ResumeLog = ResumeLog(file = null, io = Dispatchers.Unconfined),
    ) = ResumeController(
        backend = backend,
        store = store,
        settings = { settings },
        environment = environment,
        resumeLog = log,
        clock = { now },
    )

    /** Plays an album, records it, then throws the player away as process death would. */
    private suspend fun storedFromPlaying(backend: FakeBackend, store: ResumeStore): ResumeSession {
        backend.play(PlaySource.Album(AlbumId("al1")))
        backend.setRepeat(RepeatMode.All)
        repeat(4) { backend.tick(500) }
        val snapshot = ResumeSnapshot.of(backend.playerState.first(), now - 60_000)
        val session = requireNotNull(snapshot)
        store.write(session)
        return session
    }

    @Test
    fun `a resume request plays the stored queue at the stored position`() = runTest {
        val backend = FakeBackend()
        val store = MemoryStore()
        val stored = storedFromPlaying(backend, store)
        // A fresh backend, as after process death.
        val restarted = FakeBackend()
        val outcome = controller(restarted, store).resume("com.google.android.projection.gearhead")

        assertTrue(outcome.decision is ResumeDecision.Play)
        val state = restarted.playerState.first()
        assertEquals(PlaybackStatus.Playing, state.status)
        assertEquals(stored.current?.trackId, state.current?.id?.value)
        assertEquals(stored.positionMs, state.positionMs)
    }

    @Test
    fun `a signed-out app neither plays nor takes audio focus, and does not loop`() = runTest {
        val backend = FakeBackend()
        val store = MemoryStore()
        storedFromPlaying(backend, store)

        // A signed-out app with a stored queue: the car's request must come back as a
        // restored-paused with the "sign in" reason, not as silence or a crash.
        val signedOut = FakeBackend()
        signedOut.logout()
        val environment = Environment()
        val outcome = controller(signedOut, store, environment = environment)
            .resume("com.google.android.projection.gearhead")

        assertEquals(ResumePolicy.NOT_SIGNED_IN, outcome.decision.reason)
        assertTrue(outcome.decision is ResumeDecision.RestorePaused)
        assertEquals(0, environment.focusRequests)
        assertEquals(1, environment.abandons)
        // Nothing was loaded, so nothing can have started: no queue, no current track.
        assertEquals(null, signedOut.playerState.first().current)

        // Asked twice, as a car that keeps trying would: the same answer, no state built up.
        val again = controller(signedOut, store, environment = environment)
            .resume("com.google.android.projection.gearhead")
        assertEquals(ResumePolicy.NOT_SIGNED_IN, again.decision.reason)
        assertEquals(0, environment.focusRequests)
    }

    @Test
    fun `the stored shuffle and repeat are applied`() = runTest {
        val backend = FakeBackend()
        val store = MemoryStore()
        storedFromPlaying(backend, store)
        store.session = store.session?.copy(shuffle = ShuffleMode.AlbumRuns, repeat = RepeatMode.One)
        val restarted = FakeBackend()
        controller(restarted, store).resume("com.android.bluetooth")
        val state = restarted.playerState.first()
        assertEquals(ShuffleMode.AlbumRuns, state.shuffle)
        assertEquals(RepeatMode.One, state.repeat)
    }

    @Test
    fun `nothing stored and no history leaves the player alone and logs why`() = runTest {
        val store = MemoryStore()
        // No stored session and no history either: a fresh install, in other words.
        val backend = FakeBackend(failing = setOf(FakeBackend.Call.History))
        val log = ResumeLog(file = null, io = Dispatchers.Unconfined)
        val outcome = controller(backend, store, log = log).resume("com.android.systemui")
        assertTrue(outcome.decision is ResumeDecision.RestorePaused)
        assertEquals(PlaybackStatus.Idle, backend.playerState.first().status)
        assertEquals(1, log.entries.value.size)
        assertEquals("com.android.systemui", log.entries.value.first().requestedBy)
        assertEquals(ResumePolicy.NOTHING_STORED, log.entries.value.first().reason)
    }

    @Test
    fun `nothing stored falls back to the backend's history`() = runTest {
        val backend = FakeBackend()
        val history = backend.history()
        assertTrue(history is com.vanwaaij.dunlin.backend.BackendResult.Ok)
        val store = MemoryStore()
        val outcome = controller(backend, store).resume("com.google.android.projection.gearhead")
        assertTrue(outcome.decision is ResumeDecision.Play)
        assertEquals(PlaybackStatus.Playing, backend.playerState.first().status)
    }

    @Test
    fun `a call restores paused and does not play`() = runTest {
        val backend = FakeBackend()
        val store = MemoryStore()
        storedFromPlaying(backend, store)
        val restarted = FakeBackend()
        val outcome = controller(restarted, store, environment = Environment(call = true))
            .resume("com.google.android.projection.gearhead")
        assertTrue(outcome.decision is ResumeDecision.RestorePaused)
        assertEquals(PlaybackStatus.Idle, restarted.playerState.first().status)
    }

    @Test
    fun `a refused audio focus restores paused and the focus is handed back`() = runTest {
        val backend = FakeBackend()
        val store = MemoryStore()
        storedFromPlaying(backend, store)
        val environment = Environment(focus = false)
        val restarted = FakeBackend()
        val outcome = controller(restarted, store, environment = environment)
            .resume("com.google.android.projection.gearhead")
        assertTrue(outcome.decision is ResumeDecision.RestorePaused)
        assertEquals(1, environment.focusRequests)
        assertEquals(1, environment.abandons)
    }

    @Test
    fun `the notification pass asks for no audio focus and plays nothing`() = runTest {
        val backend = FakeBackend()
        val store = MemoryStore()
        storedFromPlaying(backend, store)
        val environment = Environment()
        val restarted = FakeBackend()
        val plan = controller(restarted, store, environment = environment)
            .plan("com.android.systemui", forPlayback = false)
        assertTrue(plan.decision is ResumeDecision.RestorePaused)
        assertEquals(0, environment.focusRequests)
        assertEquals(PlaybackStatus.Idle, restarted.playerState.first().status)
    }

    @Test
    fun `plan returns the stored queue without playing it`() = runTest {
        val backend = FakeBackend()
        val store = MemoryStore()
        val stored = storedFromPlaying(backend, store)
        val restarted = FakeBackend()
        val plan = controller(restarted, store).plan("com.google.android.projection.gearhead", forPlayback = true)
        assertTrue(plan.decision is ResumeDecision.Play)
        assertEquals(stored.queue.size, plan.tracks.size)
        assertEquals(stored.positionMs, plan.positionMs)
        assertEquals(stored.currentIndex, plan.startIndex)
        // Media3 starts what it is handed; the controller must not have started anything.
        assertEquals(PlaybackStatus.Idle, restarted.playerState.first().status)
    }

    @Test
    fun `plan resolves a chosen playlist into real tracks`() = runTest {
        val backend = FakeBackend()
        val store = MemoryStore()
        storedFromPlaying(backend, store)
        val plan = controller(
            FakeBackend(),
            store,
            settings = ResumeSettings(choice = ResumeChoice.ChosenPlaylist, playlistId = "pl1"),
        ).plan("com.google.android.projection.gearhead", forPlayback = true)
        assertTrue(plan.tracks.isNotEmpty())
        assertTrue(plan.tracks.all { it.title.isNotBlank() })
    }

    @Test
    fun `clearing the listening state empties the store`() = runTest {
        val backend = FakeBackend()
        val store = MemoryStore()
        storedFromPlaying(backend, store)
        val subject = controller(backend, store)
        subject.clearStoredSession()
        assertFalse(store.session != null)
    }

    @Test
    fun `the log keeps the last twenty requests, newest first`() = runTest {
        val backend = FakeBackend()
        val store = MemoryStore()
        val log = ResumeLog(file = null, io = Dispatchers.Unconfined)
        val subject = controller(backend, store, log = log)
        repeat(25) { index ->
            now += 1_000
            subject.resume("caller-$index")
        }
        assertEquals(ResumeLog.MAX, log.entries.value.size)
        assertEquals("caller-24", log.entries.value.first().requestedBy)
    }
}
