package com.vanwaaij.dunlin.domain

import androidx.compose.runtime.Immutable

/** Search results, kept in sections so the screen can render them in a fixed order. */
@Immutable
data class SearchResults(
    val query: String,
    val tracks: List<Track> = emptyList(),
    val albums: List<Album> = emptyList(),
    val artists: List<Artist> = emptyList(),
    val playlists: List<Playlist> = emptyList(),
) {
    val isEmpty: Boolean
        get() = tracks.isEmpty() && albums.isEmpty() && artists.isEmpty() && playlists.isEmpty()
}
