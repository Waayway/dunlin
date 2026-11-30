package com.vanwaaij.dunlin.domain

data class Artist(
    val id: ArtistId,
    val name: String,
    val pictureUrl: String? = null,
    val followers: Int = 0,
)

/** An artist page: top tracks and the albums, as returned by `Backend.artist`. */
data class ArtistDetail(
    val artist: Artist,
    val topTracks: List<Track>,
    val albums: List<Album>,
)
