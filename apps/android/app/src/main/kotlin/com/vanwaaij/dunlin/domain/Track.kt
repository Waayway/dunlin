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
    /**
     * The heart in [com.vanwaaij.dunlin.ui.components.TrackRow]. The Rust core does *not*
     * send this: favourites are a list (`LibraryPage.favorite_tracks`) and `set_favorite`
     * is a command, so `RustBackend` marks it from the library snapshot
     * ([com.vanwaaij.dunlin.backend.rust.FavoriteMarks]). Never expect the core to fill it.
     */
    val isFavorite: Boolean = false,
    /**
     * When the user added it to the list being shown, in Unix **seconds** (the core sends
     * `added_at_unix`); null outside a playlist or the favorites.
     */
    val addedAtEpochSecond: Long? = null,
    /** The release year, as the core sends it (`release_year`); null when TIDAL has none. */
    val releaseYear: Int? = null,
    val coverUrl: String? = null,
)
