package com.vanwaaij.dunlin.playback

import com.vanwaaij.dunlin.domain.AlbumId
import com.vanwaaij.dunlin.domain.PlaySource
import com.vanwaaij.dunlin.domain.PlaylistId
import com.vanwaaij.dunlin.domain.TrackId

/**
 * What a browse-tree node plays. Pure, so "tapping this row in the car plays that" is a
 * unit test: a track inside an album plays the album starting at that track (the car's
 * next button then continues through the album), a bare track plays only itself.
 */
object BrowseSources {

    fun of(node: MediaNode): PlaySource? = when (node) {
        is MediaNode.Album -> PlaySource.Album(AlbumId(node.id))
        is MediaNode.Playlist -> PlaySource.Playlist(PlaylistId(node.id))
        is MediaNode.Track -> when (val parent = node.parent) {
            is MediaNode.Album -> PlaySource.Album(AlbumId(parent.id), startAt = TrackId(node.id))
            is MediaNode.Playlist -> PlaySource.Playlist(PlaylistId(parent.id), startAt = TrackId(node.id))
            else -> PlaySource.SingleTrack(TrackId(node.id))
        }
        else -> null
    }
}
