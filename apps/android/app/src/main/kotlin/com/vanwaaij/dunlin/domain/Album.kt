package com.vanwaaij.dunlin.domain

import androidx.compose.runtime.Immutable

data class Album(
    val id: AlbumId,
    val title: String,
    val artistName: String,
    val artistId: ArtistId,
    /** `release_year` from the core; null when TIDAL has none, and then no year is shown. */
    val year: Int?,
    val trackCount: Int,
    val quality: Quality,
    val isExplicit: Boolean = false,
    /** TIDAL's "wholly AI-generated" album label, which the D4 shelf filter needs. */
    val isAiGenerated: Boolean = false,
    val coverUrl: String? = null,
)

/** An album with its tracks, as returned by `Backend.album`. */
@Immutable
data class AlbumDetail(
    val album: Album,
    val tracks: List<Track>,
)
