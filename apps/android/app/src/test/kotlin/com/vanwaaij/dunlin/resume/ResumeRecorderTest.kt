package com.vanwaaij.dunlin.resume

import com.vanwaaij.dunlin.backend.fake.FakeBackend
import com.vanwaaij.dunlin.domain.AlbumId
import com.vanwaaij.dunlin.domain.PlaySource
import com.vanwaaij.dunlin.domain.PlaybackStatus
import com.vanwaaij.dunlin.domain.PlayerState
import com.vanwaaij.dunlin.domain.ShuffleMode
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * What gets written, and when. The store is a fake that counts writes, so these are
 * statements about the recorder's rules rather than about a filesystem
 * ([FileResumeStoreTest] covers the disk).
 */
@OptIn(ExperimentalCoroutinesApi::class)
class ResumeRecorderTest {

    private class CountingStore : ResumeStore {
        var session: ResumeSession? = null
        var sessionWrites = 0
        var positionWrites = 0

        override suspend fun read(): ResumeSession? = session

        override suspend fun write(session: ResumeSession) {
            this.session = session
            sessionWrites += 1
        }

        override suspend fun writePosition(positionMs: Long, atEpochMs: Long) {
            session = session?.copy(positionMs = positionMs, lastPlayedAtEpochMs = atEpochMs)
            positionWrites += 1
        }

        override suspend fun clear() {
            session = null
        }
    }

    private var now = 1_000_000L

    private fun recorder(backend: FakeBackend, store: ResumeStore, scope: TestScope) =
        ResumeRecorder(backend, store, scope, clock = { now })

    @Test
    fun `the first playing state writes the whole queue`() = runTest {
        val backend = FakeBackend()
        val store = CountingStore()
        val subject = recorder(backend, store, this)
        backend.play(PlaySource.Album(AlbumId("al1")))
        subject.observe(backend.playerState.first())
        assertEquals(1, store.sessionWrites)
        assertNotNull(store.session)
        assertTrue((store.session?.queue?.size ?: 0) > 1)
    }

    @Test
    fun `a position tick within five seconds writes nothing`() = runTest {
        val backend = FakeBackend()
        val store = CountingStore()
        val subject = recorder(backend, store, this)
        backend.play(PlaySource.Album(AlbumId("al1")))
        subject.observe(backend.playerState.first())
        backend.tick(500)
        now += 500
        subject.observe(backend.playerState.first())
        assertEquals(1, store.sessionWrites)
        assertEquals(0, store.positionWrites)
    }

    @Test
    fun `the position is written once five seconds have passed`() = runTest {
        val backend = FakeBackend()
        val store = CountingStore()
        val subject = recorder(backend, store, this)
        backend.play(PlaySource.Album(AlbumId("al1")))
        subject.observe(backend.playerState.first())
        repeat(10) {
            backend.tick(500)
            now += 500
            subject.observe(backend.playerState.first())
        }
        assertEquals("the queue snapshot must not be rewritten by ticks", 1, store.sessionWrites)
        assertEquals(1, store.positionWrites)
        assertEquals(5_000L, store.session?.positionMs)
    }

    @Test
    fun `a shuffle change writes the whole queue again`() = runTest {
        val backend = FakeBackend()
        val store = CountingStore()
        val subject = recorder(backend, store, this)
        backend.play(PlaySource.Album(AlbumId("al1")))
        subject.observe(backend.playerState.first())
        backend.setShuffle(ShuffleMode.Tracks)
        subject.observe(backend.playerState.first())
        assertEquals(2, store.sessionWrites)
        assertEquals(ShuffleMode.Tracks, store.session?.shuffle)
    }

    @Test
    fun `pausing does not lose the stored session`() = runTest {
        val backend = FakeBackend()
        val store = CountingStore()
        val subject = recorder(backend, store, this)
        backend.play(PlaySource.Album(AlbumId("al1")))
        subject.observe(backend.playerState.first())
        backend.pause()
        subject.observe(backend.playerState.first())
        assertNotNull(store.session)
    }

    /**
     * The rule the brief is most insistent about: a queue that runs out must not wipe the
     * store, because "resume" then has nothing to resume.
     */
    @Test
    fun `an idle player with nothing loaded keeps the last stored session`() = runTest {
        val backend = FakeBackend()
        val store = CountingStore()
        val subject = recorder(backend, store, this)
        backend.play(PlaySource.Album(AlbumId("al1")))
        subject.observe(backend.playerState.first())
        val before = store.session
        // What the fake publishes once a queue has run out: Idle, nothing current.
        subject.observe(PlayerState(status = PlaybackStatus.Idle, current = null))
        assertEquals(before, store.session)
        assertEquals(1, store.sessionWrites)
    }

    @Test
    fun `flush writes the latest snapshot on demand`() = runTest {
        val backend = FakeBackend()
        val store = CountingStore()
        val subject = recorder(backend, store, this)
        backend.play(PlaySource.Album(AlbumId("al1")))
        subject.observe(backend.playerState.first())
        backend.tick(500)
        now += 500
        subject.observe(backend.playerState.first())
        subject.flush("activity stopped")
        testScheduler.runCurrent()
        assertEquals(2, store.sessionWrites)
        assertEquals(500L, store.session?.positionMs)
    }
}
