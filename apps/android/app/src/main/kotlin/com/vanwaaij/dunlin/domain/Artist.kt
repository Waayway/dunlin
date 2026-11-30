package com.vanwaaij.dunlin.domain

import androidx.compose.runtime.Immutable

/**
 * No follower count: the Rust core's `Artist` has none, and a number the backend cannot
 * fill is worse than no number. The artist page's subtitle counts albums instead.
 */
data class Artist(
    val id: ArtistId,
    val name: String,
    val pictureUrl: String? = null,
)

/** An artist page: top tracks and the albums, as returned by `Backend.artist`. */
@Immutable
data class ArtistDetail(
    val artist: Artist,
    val topTracks: List<Track>,
    val albums: List<Album>,
)
