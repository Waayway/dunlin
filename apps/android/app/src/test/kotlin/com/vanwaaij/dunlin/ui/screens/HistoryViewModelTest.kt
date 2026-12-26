package com.vanwaaij.dunlin.ui.screens

import com.vanwaaij.dunlin.backend.fake.FakeBackend
import com.vanwaaij.dunlin.domain.AlbumId
import com.vanwaaij.dunlin.domain.ArtistId
import com.vanwaaij.dunlin.domain.HistoryEntry
import com.vanwaaij.dunlin.domain.Quality
import com.vanwaaij.dunlin.domain.SortKey
import com.vanwaaij.dunlin.domain.Track
import com.vanwaaij.dunlin.domain.TrackId
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.setMain
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Test

/** D-8: the core's own newest-first order by default, and "2 hours ago" per row. */
@OptIn(ExperimentalCoroutinesApi::class)
class HistoryViewModelTest {

    private val dispatcher = StandardTestDispatcher()

    @Before
    fun installMainDispatcher() {
        Dispatchers.setMain(dispatcher)
    }

    @After
    fun removeMainDispatcher() {
        Dispatchers.resetMain()
    }

    private fun track(id: String) = Track(
        id = TrackId(id),
        title = id,
        artistName = "a",
        artistId = ArtistId("ar"),
        albumTitle = "al",
        albumId = AlbumId("al"),
        durationMs = 1_000,
        quality = Quality.Lossless,
    )

    @Test
    fun `the default sort key is recently played, not title`() {
        val model = HistoryViewModel(FakeBackend())
        assertEquals(SortKey.RecentlyPlayed, model.sort.value.key)
    }

    @Test
    fun `recently played leaves the backend's own order alone`() {
        val model = HistoryViewModel(FakeBackend())
        val entries = listOf(
            HistoryEntry(track("newest"), playedAtEpochSecond = 300),
            HistoryEntry(track("middle"), playedAtEpochSecond = 200),
            HistoryEntry(track("oldest"), playedAtEpochSecond = 100),
        )
        assertEquals(entries, model.sortedEntries(entries))
    }

    @Test
    fun `playedAgo reads against the clock the view model was built with`() {
        val model = HistoryViewModel(FakeBackend(), clock = { 1_000L })
        assertEquals("yesterday", model.playedAgo(HistoryEntry(track("t"), playedAtEpochSecond = 1_000L - 86_400)))
    }
}
