package com.vanwaaij.dunlin.domain

import org.junit.Assert.assertEquals
import org.junit.Test

class TrackSortingTest {

    private fun track(
        id: String,
        title: String,
        artist: String = "A",
        album: String = "Al",
        duration: Long = 1_000,
        added: Long? = 10,
        release: Int = 100,
        popularity: Int = 50,
        number: Int = 1,
    ) = Track(
        id = TrackId(id),
        title = title,
        artistName = artist,
        artistId = ArtistId("ar"),
        albumTitle = album,
        albumId = AlbumId("al"),
        durationMs = duration,
        quality = Quality.Lossless,
        trackNumber = number,
        popularity = popularity,
        addedAtEpochSecond = added,
        releaseYear = release,
    )

    private val tracks = listOf(
        track("1", "Charlie", artist = "Zed", duration = 3_000, added = 30, release = 300, popularity = 10),
        track("2", "alpha", artist = "Mint", duration = 1_000, added = 10, release = 100, popularity = 90),
        track("3", "Bravo", artist = "alder", duration = 2_000, added = 20, release = 200, popularity = 50),
    )

    private fun ids(order: SortOrder) = TrackSorting.sort(tracks, order).map { it.id.value }

    @Test
    fun `playlist order leaves the list untouched`() {
        assertEquals(listOf("1", "2", "3"), ids(SortOrder(SortKey.PlaylistOrder)))
    }

    @Test
    fun `playlist order descending reverses the list`() {
        assertEquals(
            listOf("3", "2", "1"),
            ids(SortOrder(SortKey.PlaylistOrder, SortDirection.Descending)),
        )
    }

    @Test
    fun `title sorts case-insensitively`() {
        assertEquals(listOf("2", "3", "1"), ids(SortOrder(SortKey.Title)))
    }

    @Test
    fun `artist sorts case-insensitively`() {
        assertEquals(listOf("3", "2", "1"), ids(SortOrder(SortKey.Artist)))
    }

    @Test
    fun `duration, date added, release date and popularity each sort ascending`() {
        assertEquals(listOf("2", "3", "1"), ids(SortOrder(SortKey.Duration)))
        assertEquals(listOf("2", "3", "1"), ids(SortOrder(SortKey.DateAdded)))
        assertEquals(listOf("2", "3", "1"), ids(SortOrder(SortKey.ReleaseDate)))
        assertEquals(listOf("1", "3", "2"), ids(SortOrder(SortKey.Popularity)))
    }

    @Test
    fun `descending is the exact reverse of ascending`() {
        SortKey.entries.forEach { key ->
            assertEquals(
                "key $key",
                ids(SortOrder(key)).reversed(),
                ids(SortOrder(key, SortDirection.Descending)),
            )
        }
    }

    @Test
    fun `tracks with no added date sort last`() {
        val withNull = tracks + track("4", "Delta", added = null)
        val sorted = TrackSorting.sort(withNull, SortOrder(SortKey.DateAdded)).map { it.id.value }
        assertEquals("4", sorted.last())
    }

    @Test
    fun `album sort breaks ties by disc then track number`() {
        val sameAlbum = listOf(
            track("b", "b", album = "One", number = 2),
            track("a", "a", album = "One", number = 1),
        )
        assertEquals(
            listOf("a", "b"),
            TrackSorting.sort(sameAlbum, SortOrder(SortKey.Album)).map { it.id.value },
        )
    }

    @Test
    fun `a list with no manual order does not offer playlist order, and only history offers recently played`() {
        val manualOnly = TrackSorting.keysFor(hasManualOrder = true)
        assertEquals(SortKey.entries.size - 1, manualOnly.size)
        assertEquals(false, manualOnly.contains(SortKey.RecentlyPlayed))

        val withoutManual = TrackSorting.keysFor(hasManualOrder = false)
        assertEquals(SortKey.entries.size - 2, withoutManual.size)
        assertEquals(false, withoutManual.contains(SortKey.PlaylistOrder))
        assertEquals(false, withoutManual.contains(SortKey.RecentlyPlayed))

        val history = TrackSorting.keysFor(hasManualOrder = false, hasPlayHistory = true)
        assertEquals(SortKey.entries.size - 1, history.size)
        assertEquals(true, history.contains(SortKey.RecentlyPlayed))
        assertEquals(false, history.contains(SortKey.PlaylistOrder))
    }

    @Test
    fun `recently played is a pass-through, like playlist order`() {
        assertEquals(listOf("1", "2", "3"), ids(SortOrder(SortKey.RecentlyPlayed)))
        assertEquals(
            listOf("3", "2", "1"),
            ids(SortOrder(SortKey.RecentlyPlayed, SortDirection.Descending)),
        )
    }

    @Test
    fun `sortBy keeps a track's own element together, so a repeated track keeps both rows`() {
        data class Play(val label: String, val track: Track)

        val plays = listOf(
            Play("first play", tracks[0]),
            Play("second play", tracks[0]),
            Play("other", tracks[1]),
        )
        val sorted = TrackSorting.sortBy(plays, SortOrder(SortKey.Title)) { it.track }
        assertEquals(listOf("other", "first play", "second play"), sorted.map { it.label })
    }

    @Test
    fun `sorting is stable for equal keys`() {
        val equal = listOf(track("x", "same"), track("y", "same"), track("z", "same"))
        assertEquals(
            listOf("x", "y", "z"),
            TrackSorting.sort(equal, SortOrder(SortKey.Title)).map { it.id.value },
        )
    }
}
