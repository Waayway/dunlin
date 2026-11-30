package com.vanwaaij.dunlin.domain

import androidx.compose.runtime.Immutable

/**
 * Shaped like the core's `Playlist`: no duration (the detail page sums its tracks) and no
 * mosaic covers (TIDAL gives one cover or none), and the creator may be missing — then no
 * "By ..." line is shown rather than an empty one.
 */
@Immutable
data class Playlist(
    val id: PlaylistId,
    val title: String,
    val creatorName: String?,
    val trackCount: Int,
    val description: String? = null,
    val coverUrl: String? = null,
)

@Immutable
data class PlaylistDetail(
    val playlist: Playlist,
    val tracks: List<Track>,
)
