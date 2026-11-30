package com.vanwaaij.dunlin.domain

import androidx.compose.runtime.Immutable

/** The user's library: favorites and playlists, as the Collection screen shows them. */
@Immutable
data class Library(
    val favoriteTracks: List<Track>,
    val albums: List<Album>,
    val artists: List<Artist>,
    val playlists: List<Playlist>,
)

/** One listening-history entry. */
data class HistoryEntry(
    val track: Track,
    val playedAtEpochSecond: Long,
)
