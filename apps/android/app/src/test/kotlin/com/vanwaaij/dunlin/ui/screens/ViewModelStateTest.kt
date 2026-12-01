package com.vanwaaij.dunlin.ui.screens

import com.vanwaaij.dunlin.backend.BackendResult
import com.vanwaaij.dunlin.backend.fake.FakeBackend
import com.vanwaaij.dunlin.backend.fake.FixtureCatalogue
import com.vanwaaij.dunlin.domain.AlbumId
import com.vanwaaij.dunlin.domain.PlaySource
import com.vanwaaij.dunlin.domain.SortKey
import com.vanwaaij.dunlin.domain.SortOrder
import com.vanwaaij.dunlin.ui.feedback.ActionFeedback
import com.vanwaaij.dunlin.ui.feedback.ActionNotice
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
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

/**
 * The ViewModels' state transitions against a fake [com.vanwaaij.dunlin.backend.Backend]:
 * Loading first, then Ok or Failed. `viewModelScope` runs on `Dispatchers.Main`, so the
 * test dispatcher has to be installed before a ViewModel is built.
 */
@OptIn(ExperimentalCoroutinesApi::class)
class ViewModelStateTest {

    private val dispatcher = StandardTestDispatcher()
    private val catalogue = FixtureCatalogue(seed = FakeBackend.DEFAULT_SEED)

    @Before
    fun setUp() = Dispatchers.setMain(dispatcher)

    @After
    fun tearDown() = Dispatchers.resetMain()

    @Test
    fun `home starts loading and ends in ok`() = runTest(dispatcher) {
        val viewModel = HomeViewModel(FakeBackend())
        assertEquals(BackendResult.Loading, viewModel.state.value)
        advanceUntilIdle()
        assertTrue(viewModel.state.value is BackendResult.Ok)
    }

    @Test
    fun `home surfaces the backend failure instead of an empty screen`() = runTest(dispatcher) {
        val viewModel = HomeViewModel(FakeBackend(failing = setOf(FakeBackend.Call.Home)))
        advanceUntilIdle()
        val state = viewModel.state.value
        assertTrue(state is BackendResult.Failed)
        assertTrue((state as BackendResult.Failed).message.isNotBlank())
    }

    @Test
    fun `search with a blank query is ok and empty, never loading`() = runTest(dispatcher) {
        val viewModel = SearchViewModel(FakeBackend())
        viewModel.onQueryChange("   ")
        advanceUntilIdle()
        val state = viewModel.state.value
        assertTrue(state is BackendResult.Ok)
        assertTrue((state as BackendResult.Ok).value.isEmpty)
    }

    @Test
    fun `search finds a track by its exact title`() = runTest(dispatcher) {
        val viewModel = SearchViewModel(FakeBackend())
        val title = catalogue.allTracks.first().title
        viewModel.onQueryChange(title)
        advanceUntilIdle()
        val results = (viewModel.state.value as BackendResult.Ok).value
        assertTrue(results.tracks.any { it.title == title })
    }

    @Test
    fun `an unknown album id ends in failed`() = runTest(dispatcher) {
        val viewModel = AlbumViewModel(FakeBackend(), AlbumId("does-not-exist"))
        advanceUntilIdle()
        assertTrue(viewModel.state.value is BackendResult.Failed)
    }

    @Test
    fun `the album view model applies its sort order to the tracks`() = runTest(dispatcher) {
        val viewModel = AlbumViewModel(FakeBackend(), catalogue.albums.first().id)
        advanceUntilIdle()
        val detail = (viewModel.state.value as BackendResult.Ok).value
        viewModel.setSort(SortOrder(SortKey.Title))
        val titles = viewModel.sortedTracks(detail).map { it.title }
        assertEquals(titles.sortedWith(String.CASE_INSENSITIVE_ORDER), titles)
    }

    @Test
    fun `the playlist view model defaults to playlist order`() = runTest(dispatcher) {
        val backend = FakeBackend()
        val library = (backend.library() as BackendResult.Ok).value
        val viewModel = PlaylistViewModel(backend, library.playlists.first().id)
        advanceUntilIdle()
        assertEquals(SortKey.PlaylistOrder, viewModel.sort.value.key)
        val detail = (viewModel.state.value as BackendResult.Ok).value
        assertEquals(detail.tracks, viewModel.sortedTracks(detail))
    }

    @Test
    fun `the player view model reports a blocked AI track as a message`() = runTest(dispatcher) {
        val aiAlbum = catalogue.albums.first { it.title == "Synthetic Dawn" }
        val feedback = ActionFeedback()
        val notices = mutableListOf<ActionNotice>()
        val collector = launch { feedback.notices.collect { notices += it } }
        val viewModel = PlayerViewModel(FakeBackend(allowAiTracks = false), feedback)

        viewModel.play(PlaySource.Album(aiAlbum.id))
        advanceUntilIdle()

        // The backend's own sentence, unwrapped: `UserAction.Play` has no verb of its own
        // because this one already reads as English.
        assertEquals("AI tracks are off: turn on to play", notices.single().message)
        collector.cancel()
    }

    @Test
    fun `the now playing view model loads lyrics once per track`() = runTest(dispatcher) {
        val viewModel = NowPlayingViewModel(FakeBackend())
        val track = catalogue.allTracks.first { it.trackNumber % 4 != 0 }
        viewModel.loadLyrics(track.id)
        advanceUntilIdle()
        assertTrue(viewModel.lyrics.value is BackendResult.Ok)
        // A repeat call for the same track must not drop back to Loading.
        viewModel.loadLyrics(track.id)
        assertTrue(viewModel.lyrics.value is BackendResult.Ok)
    }

    @Test
    fun `now playing with nothing playing says so instead of spinning`() = runTest(dispatcher) {
        val viewModel = NowPlayingViewModel(FakeBackend())
        viewModel.loadLyrics(null)
        advanceUntilIdle()
        assertTrue(viewModel.lyrics.value is BackendResult.Failed)
    }
}
