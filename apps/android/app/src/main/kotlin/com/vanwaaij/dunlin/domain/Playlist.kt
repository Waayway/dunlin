package com.vanwaaij.dunlin.domain

data class Playlist(
    val id: PlaylistId,
    val title: String,
    val creatorName: String,
    val trackCount: Int,
    val durationMs: Long,
    /** Up to four covers for the 2x2 mosaic fallback when the playlist has no image. */
    val coverUrl: String? = null,
    val mosaicCoverUrls: List<String> = emptyList(),
)

data class PlaylistDetail(
    val playlist: Playlist,
    val tracks: List<Track>,
)
