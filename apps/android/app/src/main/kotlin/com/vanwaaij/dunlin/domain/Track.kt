package com.vanwaaij.dunlin.domain

/**
 * One playable track. Mirrors the Rust `app-core` Track plus the two flags the desktop
 * keeps in `Track.meta`: whether TIDAL tagged it as AI-generated, and whether it is explicit.
 */
data class Track(
    val id: TrackId,
    val title: String,
    val artistName: String,
    val artistId: ArtistId,
    val albumTitle: String,
    val albumId: AlbumId,
    val durationMs: Long,
    val quality: Quality,
    val trackNumber: Int = 1,
    val discNumber: Int = 1,
    val popularity: Int = 0,
    val isExplicit: Boolean = false,
    /** TIDAL's AI label. Untagged AI tracks cannot be detected (decision D4). */
    val isAiGenerated: Boolean = false,
    val isFavorite: Boolean = false,
    /** When the user added it to the list being shown; null outside a playlist/favorites. */
    val addedAtEpochDay: Long? = null,
    val releaseEpochDay: Long = 0,
    val coverUrl: String? = null,
)
