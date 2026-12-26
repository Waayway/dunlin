package com.vanwaaij.dunlin.ui.screens

import com.vanwaaij.dunlin.domain.AlbumId
import com.vanwaaij.dunlin.domain.ArtistId
import com.vanwaaij.dunlin.domain.HistoryEntry
import com.vanwaaij.dunlin.domain.Quality
import com.vanwaaij.dunlin.domain.Track
import com.vanwaaij.dunlin.domain.TrackId
import org.junit.Assert.assertEquals
import org.junit.Test

class HistoryScreenKeyTest {

    private fun track(id: String) = Track(
        id = TrackId(id),
        title = "t",
        artistName = "a",
        artistId = ArtistId("ar"),
        albumTitle = "al",
        albumId = AlbumId("al"),
        durationMs = 1_000,
        quality = Quality.Lossless,
    )

    @Test
    fun `playing the same track twice still gets two distinct row keys`() {
        // D-7: history can legitimately repeat a track (that is the point of a history
        // list), and the id alone crashed Compose with "Key was already used".
        val sameTrack = track("same-id")
        val entries = listOf(
            HistoryEntry(sameTrack, playedAtEpochSecond = 200),
            HistoryEntry(track("other"), playedAtEpochSecond = 150),
            HistoryEntry(sameTrack, playedAtEpochSecond = 100),
        )
        val keys = entries.mapIndexed { index, entry -> historyRowKey(index, entry) }
        assertEquals(keys.size, keys.toSet().size)
    }
}
