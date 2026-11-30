package com.vanwaaij.dunlin.domain

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class ShuffleOrderTest {

    private fun track(id: String, artist: String, album: String) = Track(
        id = TrackId(id),
        title = "Title $id",
        artistName = artist,
        artistId = ArtistId(artist),
        albumTitle = album,
        albumId = AlbumId(album),
        durationMs = 1_000,
        quality = Quality.Lossless,
    )

    private val tracks = (1..24).map { index ->
        val artist = "Artist ${index % 6}"
        track(id = index.toString(), artist = artist, album = "Album ${index % 4}")
    }

    @Test
    fun `off returns the list unchanged`() {
        assertEquals(tracks, ShuffleOrder.shuffleTracks(tracks, ShuffleMode.Off, seed = 1))
    }

    @Test
    fun `every mode keeps every track exactly once`() {
        ShuffleMode.entries.forEach { mode ->
            val out = ShuffleOrder.shuffleTracks(tracks, mode, seed = 7)
            assertEquals("mode $mode", tracks.size, out.size)
            assertEquals("mode $mode", tracks.map { it.id }.toSet(), out.map { it.id }.toSet())
        }
    }

    @Test
    fun `the same seed gives the same order and a different seed does not`() {
        val a = ShuffleOrder.shuffleTracks(tracks, ShuffleMode.Tracks, seed = 42)
        val b = ShuffleOrder.shuffleTracks(tracks, ShuffleMode.Tracks, seed = 42)
        val c = ShuffleOrder.shuffleTracks(tracks, ShuffleMode.Tracks, seed = 43)
        assertEquals(a, b)
        assertNotEquals(a, c)
    }

    @Test
    fun `shuffle does not actually leave the list in its original order`() {
        assertNotEquals(tracks, ShuffleOrder.shuffleTracks(tracks, ShuffleMode.Tracks, seed = 9))
    }

    @Test
    fun `shuffle avoids putting the same artist back to back`() {
        // Six artists over 24 tracks: a correct spread leaves no adjacent pair at all.
        val out = ShuffleOrder.shuffleTracks(tracks, ShuffleMode.Tracks, seed = 5)
        val adjacent = out.zipWithNext().count { (a, b) -> a.artistName == b.artistName }
        assertEquals(0, adjacent)
    }

    @Test
    fun `keeping album runs holds each album together`() {
        val out = ShuffleOrder.shuffleTracks(tracks, ShuffleMode.AlbumRuns, seed = 3)
        val blockCount = out.map { it.albumTitle }.zipWithNext().count { (a, b) -> a != b } + 1
        assertEquals(tracks.map { it.albumTitle }.distinct().size, blockCount)
    }

    @Test
    fun `keeping artist runs holds each artist together and keeps the inner order`() {
        val out = ShuffleOrder.shuffleTracks(tracks, ShuffleMode.ArtistRuns, seed = 3)
        val blockCount = out.map { it.artistName }.zipWithNext().count { (a, b) -> a != b } + 1
        assertEquals(tracks.map { it.artistName }.distinct().size, blockCount)
        tracks.map { it.artistName }.distinct().forEach { artist ->
            assertEquals(
                tracks.filter { it.artistName == artist }.map { it.id },
                out.filter { it.artistName == artist }.map { it.id },
            )
        }
    }

    @Test
    fun `a list too short to spread is returned as shuffled`() {
        val two = tracks.take(2)
        assertTrue(ShuffleOrder.shuffleTracks(two, ShuffleMode.Tracks, seed = 1).size == 2)
    }
}
