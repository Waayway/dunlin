package com.vanwaaij.dunlin.domain

import org.junit.Assert.assertEquals
import org.junit.Test

class TrackListKeyTest {

    private fun track(id: String) = Track(
        id = TrackId(id),
        title = "t",
        artistName = "a",
        artistId = ArtistId("ar"),
        albumTitle = "al",
        albumId = AlbumId("al"),
        durationMs = 1_000,
        quality = Quality.Lossless,
        trackNumber = 1,
        popularity = 0,
    )

    @Test
    fun `the same track twice still gets two distinct keys`() {
        // D-7: a playlist (or history) with a repeated track crashed Compose with
        // "Key was already used" before the key took the row's position into account.
        val repeated = track("same-id")
        val rows = listOf(repeated, track("other"), repeated)
        val keys = rows.mapIndexed { index, track -> trackListKey(index, track) }
        assertEquals(keys.size, keys.toSet().size)
    }
}
