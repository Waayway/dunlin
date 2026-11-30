package com.vanwaaij.dunlin.domain

import androidx.compose.runtime.Immutable

/**
 * What the user asked to play. The backend turns this into a queue; the UI never builds a
 * queue itself, which is why the same call works against the fake and the Rust core.
 */
sealed interface PlaySource {
    data class SingleTrack(val id: TrackId) : PlaySource

    data class Album(val id: AlbumId, val startAt: TrackId? = null) : PlaySource

    data class Playlist(val id: PlaylistId, val startAt: TrackId? = null) : PlaySource

    data class ArtistTopTracks(val id: ArtistId, val startAt: TrackId? = null) : PlaySource

    /** An explicit list, used by search results and the history page. */
    @Immutable
    data class Tracks(val tracks: List<TrackId>, val label: String, val startAt: TrackId? = null) : PlaySource
}
