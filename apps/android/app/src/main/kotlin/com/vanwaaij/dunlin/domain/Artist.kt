package com.vanwaaij.dunlin.domain

import androidx.compose.runtime.Immutable

data class Artist(
    val id: ArtistId,
    val name: String,
    val pictureUrl: String? = null,
    val followers: Int = 0,
)

/** An artist page: top tracks and the albums, as returned by `Backend.artist`. */
@Immutable
data class ArtistDetail(
    val artist: Artist,
    val topTracks: List<Track>,
    val albums: List<Album>,
)
