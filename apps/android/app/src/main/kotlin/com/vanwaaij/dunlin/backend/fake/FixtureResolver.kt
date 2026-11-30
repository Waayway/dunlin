package com.vanwaaij.dunlin.backend.fake

import com.vanwaaij.dunlin.domain.PlaySource
import com.vanwaaij.dunlin.domain.Track
import com.vanwaaij.dunlin.domain.TrackId

/** A [PlaySource] turned into a concrete list, its label and where to start. */
internal class ResolvedSource(
    val tracks: List<Track>,
    val label: String,
    val startAt: TrackId?,
)

/**
 * Turns a [PlaySource] into tracks from the fixture catalogue. Its own file because this is
 * the one piece of [FakeBackend] that phase 8 will not need: the Rust core resolves a play
 * source itself.
 *
 * Returns null when the source names nothing that exists, which [FakeBackend] reports as a
 * failure rather than silently playing something else.
 */
internal fun FixtureCatalogue.resolve(source: PlaySource): ResolvedSource? = when (source) {
    is PlaySource.SingleTrack -> allTracks.firstOrNull { it.id == source.id }
        ?.let { ResolvedSource(listOf(it), it.albumTitle, source.id) }

    is PlaySource.Album -> tracksByAlbum[source.id.value]?.let { tracks ->
        ResolvedSource(tracks, albums.firstOrNull { it.id == source.id }?.title ?: "Album", source.startAt)
    }

    is PlaySource.Playlist -> playlists.indexOfFirst { it.id == source.id }
        .takeIf { it >= 0 }
        ?.let { ResolvedSource(playlistTracks(it), playlists[it].title, source.startAt) }

    is PlaySource.ArtistTopTracks -> topTracksOf(source.id).takeIf { it.isNotEmpty() }
        ?.let { tracks ->
            ResolvedSource(tracks, artists.firstOrNull { it.id == source.id }?.name ?: "Artist", source.startAt)
        }

    is PlaySource.Tracks -> source.tracks
        .mapNotNull { id -> allTracks.firstOrNull { it.id == id } }
        .takeIf { it.isNotEmpty() }
        ?.let { ResolvedSource(it, source.label, source.startAt) }
}
