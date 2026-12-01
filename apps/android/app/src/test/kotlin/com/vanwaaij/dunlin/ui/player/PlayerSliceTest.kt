package com.vanwaaij.dunlin.ui.player

import com.vanwaaij.dunlin.backend.fake.FakeBackend
import com.vanwaaij.dunlin.backend.fake.FixtureCatalogue
import com.vanwaaij.dunlin.domain.PlaySource
import com.vanwaaij.dunlin.domain.PlaybackStatus
import com.vanwaaij.dunlin.domain.PlayerState
import com.vanwaaij.dunlin.ui.feedback.ActionFeedback
import com.vanwaaij.dunlin.ui.screens.PlayerViewModel
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Before
import org.junit.Test

/**
 * The point of phase 9b's step 3: a position tick must reach the seek bar and nothing else.
 *
 * Each test collects one of [PlayerViewModel]'s narrow flows, ticks the fake player, and
 * counts the emissions. `distinctUntilChanged` is what has to hold here — if someone widens
 * a slice again (or drops the `distinctUntilChanged`), these counts go up and the tests fail.
 */
@OptIn(ExperimentalCoroutinesApi::class)
class PlayerSliceTest {

    private val dispatcher = StandardTestDispatcher()
    private val catalogue = FixtureCatalogue(seed = FakeBackend.DEFAULT_SEED)

    @Before
    fun setUp() = Dispatchers.setMain(dispatcher)

    @After
    fun tearDown() = Dispatchers.resetMain()

    @Test
    fun `the transport slice does not emit when only the position moves`() = runTest(dispatcher) {
        val backend = FakeBackend()
        val viewModel = PlayerViewModel(backend, ActionFeedback())
        val seen = mutableListOf<TransportState>()
        val job = launch { viewModel.transport.collect { seen += it } }

        viewModel.play(PlaySource.Album(catalogue.albums.first().id))
        advanceUntilIdle()
        val afterPlay = seen.size

        // Drained after every tick: a StateFlow conflates, so ten ticks in a row without
        // letting the collector run would look like one emission whatever the slice does.
        repeat(10) {
            backend.tick(500)
            advanceUntilIdle()
        }

        assertEquals(afterPlay, seen.size)
        job.cancel()
    }

    @Test
    fun `the queue slice does not emit when only the position moves`() = runTest(dispatcher) {
        val backend = FakeBackend()
        val viewModel = PlayerViewModel(backend, ActionFeedback())
        val seen = mutableListOf<QueueState>()
        val job = launch { viewModel.queue.collect { seen += it } }

        viewModel.play(PlaySource.Album(catalogue.albums.first().id))
        advanceUntilIdle()
        val afterPlay = seen.size

        // Drained after every tick: a StateFlow conflates, so ten ticks in a row without
        // letting the collector run would look like one emission whatever the slice does.
        repeat(10) {
            backend.tick(500)
            advanceUntilIdle()
        }

        assertEquals(afterPlay, seen.size)
        job.cancel()
    }

    @Test
    fun `the current track id does not emit when only the position moves`() = runTest(dispatcher) {
        val backend = FakeBackend()
        val viewModel = PlayerViewModel(backend, ActionFeedback())
        val seen = mutableListOf<Any?>()
        val job = launch { viewModel.currentTrackId.collect { seen += it } }

        viewModel.play(PlaySource.Album(catalogue.albums.first().id))
        advanceUntilIdle()
        val afterPlay = seen.size

        // Drained after every tick: a StateFlow conflates, so ten ticks in a row without
        // letting the collector run would look like one emission whatever the slice does.
        repeat(10) {
            backend.tick(500)
            advanceUntilIdle()
        }

        assertEquals(afterPlay, seen.size)
        job.cancel()
    }

    @Test
    fun `the position slice is the one that does emit on every tick`() = runTest(dispatcher) {
        val backend = FakeBackend()
        val viewModel = PlayerViewModel(backend, ActionFeedback())
        val seen = mutableListOf<PlaybackPosition>()
        val job = launch { viewModel.position.collect { seen += it } }

        viewModel.play(PlaySource.Album(catalogue.albums.first().id))
        advanceUntilIdle()
        val afterPlay = seen.size

        // Drained after every tick: a StateFlow conflates, so ten ticks in a row without
        // letting the collector run would look like one emission whatever the slice does.
        repeat(10) {
            backend.tick(500)
            advanceUntilIdle()
        }

        assertEquals(afterPlay + 10, seen.size)
        job.cancel()
    }

    @Test
    fun `the transport slice does emit when the track or the status changes`() = runTest(dispatcher) {
        val backend = FakeBackend()
        val viewModel = PlayerViewModel(backend, ActionFeedback())
        val seen = mutableListOf<TransportState>()
        val job = launch { viewModel.transport.collect { seen += it } }

        viewModel.play(PlaySource.Album(catalogue.albums.first().id))
        advanceUntilIdle()
        val afterPlay = seen.size

        viewModel.playPause()
        advanceUntilIdle()
        assertEquals(afterPlay + 1, seen.size)
        assertEquals(PlaybackStatus.Paused, seen.last().status)

        viewModel.playPause()
        viewModel.next()
        advanceUntilIdle()
        assertNotEquals(seen[afterPlay - 1].current?.id, seen.last().current?.id)
        job.cancel()
    }

    @Test
    fun `the slices are plain projections of one snapshot`() {
        val track = catalogue.allTracks.first()
        val state = PlayerState(
            status = PlaybackStatus.Playing,
            current = track,
            positionMs = 12_345,
            // `durationMs` is the transport's own field now, not a getter off the track:
            // the core sends the stream's duration, which can differ from the catalogue's.
            durationMs = track.durationMs,
            contextLabel = "Low Water",
        )

        assertEquals(track, TransportState.of(state).current)
        assertEquals(PlaybackStatus.Playing, TransportState.of(state).status)
        assertEquals(12_345L, PlaybackPosition.of(state).positionMs)
        assertEquals(track.durationMs, PlaybackPosition.of(state).durationMs)
        assertEquals("Low Water", QueueState.of(state).contextLabel)
        // Two snapshots that differ only in the position give an equal transport slice,
        // which is exactly what distinctUntilChanged swallows.
        assertEquals(
            TransportState.of(state),
            TransportState.of(state.copy(positionMs = 60_000)),
        )
        assertNotEquals(
            PlaybackPosition.of(state),
            PlaybackPosition.of(state.copy(positionMs = 60_000)),
        )
    }

    @Test
    fun `the position fraction stays inside zero and one`() {
        assertEquals(0f, PlaybackPosition(positionMs = 500, durationMs = 0).fraction, 0f)
        assertEquals(0.5f, PlaybackPosition(positionMs = 500, durationMs = 1_000).fraction, 0.001f)
        assertEquals(1f, PlaybackPosition(positionMs = 5_000, durationMs = 1_000).fraction, 0f)
    }
}
