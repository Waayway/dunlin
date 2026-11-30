package com.vanwaaij.dunlin.domain

import androidx.compose.runtime.Immutable

/**
 * One card on a Home shelf. A TIDAL home section holds albums, playlists **or** artists,
 * which is why a shelf is not a list of albums: `dunlin_core::dto::HomeItem` is this enum
 * and the row renders one card shape per case.
 */
@Immutable
sealed interface HomeItem {
    /** The list key: unique within a shelf, and stable across reloads. */
    val key: String

    data class AlbumItem(val album: Album) : HomeItem {
        override val key: String get() = "al-${album.id.value}"
    }

    data class PlaylistItem(val playlist: Playlist) : HomeItem {
        override val key: String get() = "pl-${playlist.id.value}"
    }

    data class ArtistItem(val artist: Artist) : HomeItem {
        override val key: String get() = "ar-${artist.id.value}"
    }
}

/** A horizontal row on Home: a title and the items in it. */
@Immutable
data class Shelf(
    val id: String,
    val title: String,
    val items: List<HomeItem>,
    /** True for shelves Dunlin recommends itself, which the AI filter empties (D4). */
    val isRecommendation: Boolean = false,
)

@Immutable
data class HomeFeed(
    val shelves: List<Shelf>,
)
