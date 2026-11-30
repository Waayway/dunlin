package com.vanwaaij.dunlin.images

import com.vanwaaij.dunlin.domain.AlbumId
import com.vanwaaij.dunlin.domain.ArtistId
import com.vanwaaij.dunlin.domain.Quality
import com.vanwaaij.dunlin.domain.Track
import com.vanwaaij.dunlin.domain.TrackId
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** Which four covers a coverless playlist's 2x2 is made of. */
class PlaylistMosaicsTest {

    private fun track(id: String, album: String, cover: String?) = Track(
        id = TrackId(id),
        title = "Track $id",
        artistName = "Artist",
        artistId = ArtistId("ar1"),
        albumTitle = "Album $album",
        albumId = AlbumId(album),
        durationMs = 200_000,
        quality = Quality.Lossless,
        coverUrl = cover,
    )

    private fun cover(album: String) = "https://resources.tidal.com/images/$album/640x640.jpg"

    @Test
    fun `four distinct albums in playlist order`() {
        val covers = PlaylistMosaics.distinctCovers(
            listOf(
                track("1", "a", cover("a")),
                track("2", "b", cover("b")),
                track("3", "c", cover("c")),
                track("4", "d", cover("d")),
                track("5", "e", cover("e")),
            ),
        )
        assertEquals(listOf("a", "b", "c", "d"), covers.map { it.second })
        assertEquals(cover("a"), covers.first().first)
    }

    @Test
    fun `an album is never repeated`() {
        val covers = PlaylistMosaics.distinctCovers(
            listOf(
                track("1", "a", cover("a")),
                track("2", "a", cover("a")),
                track("3", "a", cover("a")),
                track("4", "b", cover("b")),
            ),
        )
        assertEquals(listOf("a", "b"), covers.map { it.second })
    }

    @Test
    fun `tracks with no cover are skipped`() {
        val covers = PlaylistMosaics.distinctCovers(
            listOf(
                track("1", "a", null),
                track("2", "b", cover("b")),
            ),
        )
        assertEquals(listOf("b"), covers.map { it.second })
    }

    @Test
    fun `never more than four`() {
        val covers = PlaylistMosaics.distinctCovers(
            (1..20).map { track("$it", "album$it", cover("album$it")) },
        )
        assertEquals(PlaylistMosaics.TILES, covers.size)
    }

    @Test
    fun `an empty playlist is no mosaic at all`() {
        assertTrue(PlaylistMosaics.distinctCovers(emptyList()).isEmpty())
    }

    @Test
    fun `one album is below the minimum, so the caller falls back to a single cover`() {
        val covers = PlaylistMosaics.distinctCovers(listOf(track("1", "a", cover("a"))))
        assertTrue(covers.size < PlaylistMosaics.MINIMUM)
    }
}
