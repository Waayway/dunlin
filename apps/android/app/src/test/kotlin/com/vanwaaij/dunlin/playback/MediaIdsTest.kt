package com.vanwaaij.dunlin.playback

import com.vanwaaij.dunlin.domain.AlbumId
import com.vanwaaij.dunlin.domain.PlaySource
import com.vanwaaij.dunlin.domain.PlaylistId
import com.vanwaaij.dunlin.domain.TrackId
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/**
 * Android Auto hands back exactly the media id it was given, so every node has to survive
 * the round trip — a browse tree that cannot read its own ids answers every tap with
 * "nothing to play".
 */
class MediaIdsTest {

    private val nodes = listOf(
        MediaNode.Root,
        MediaNode.Recent,
        MediaNode.Playlists,
        MediaNode.Albums,
        MediaNode.Favorites,
        MediaNode.Search,
        MediaNode.Album("al1"),
        MediaNode.Playlist("pl1"),
        MediaNode.Track("t1", null),
        MediaNode.Track("t1", MediaNode.Favorites),
        MediaNode.Track("t1", MediaNode.Album("al1")),
        MediaNode.Track("t1", MediaNode.Playlist("pl1")),
    )

    @Test
    fun `every node round trips`() {
        nodes.forEach { node ->
            assertEquals(node, MediaIds.decode(MediaIds.encode(node)))
        }
    }

    @Test
    fun `the ids are the documented strings`() {
        assertEquals("root", MediaIds.encode(MediaNode.Root))
        assertEquals("recent", MediaIds.encode(MediaNode.Recent))
        assertEquals("album/al1", MediaIds.encode(MediaNode.Album("al1")))
        assertEquals(
            "playlist/pl1/track/t1",
            MediaIds.encode(MediaNode.Track("t1", MediaNode.Playlist("pl1"))),
        )
    }

    @Test
    fun `an id holding a slash round trips`() {
        val node = MediaNode.Playlist("a/b")
        assertEquals(node, MediaIds.decode(MediaIds.encode(node)))
    }

    @Test
    fun `an id this app never made decodes to null`() {
        assertNull(MediaIds.decode(""))
        assertNull(MediaIds.decode("nonsense"))
        assertNull(MediaIds.decode("album/a/b/c/d"))
    }

    @Test
    fun `a track inside an album plays the album from that track`() {
        val source = BrowseSources.of(MediaNode.Track("t5", MediaNode.Album("al2")))
        assertEquals(PlaySource.Album(AlbumId("al2"), startAt = TrackId("t5")), source)
    }

    @Test
    fun `a track inside a playlist plays the playlist from that track`() {
        val source = BrowseSources.of(MediaNode.Track("t5", MediaNode.Playlist("pl2")))
        assertEquals(PlaySource.Playlist(PlaylistId("pl2"), startAt = TrackId("t5")), source)
    }

    @Test
    fun `a bare track plays only itself, and a folder plays nothing`() {
        assertEquals(PlaySource.SingleTrack(TrackId("t5")), BrowseSources.of(MediaNode.Track("t5", null)))
        assertNull(BrowseSources.of(MediaNode.Root))
        assertNull(BrowseSources.of(MediaNode.Search))
    }
}
