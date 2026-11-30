package com.vanwaaij.dunlin.ui.nav

/**
 * Every destination, as a route string. Kept as plain strings (not type-safe routes) so
 * the set is readable in one screenful and deep links stay obvious.
 */
object Routes {
    const val HOME = "home"
    const val SEARCH = "search"
    const val COLLECTION = "collection"
    const val HISTORY = "history"
    const val SETTINGS = "settings"
    const val QUEUE = "queue"
    const val NOW_PLAYING = "now-playing"

    private const val ALBUM_BASE = "album"
    private const val ARTIST_BASE = "artist"
    private const val PLAYLIST_BASE = "playlist"

    const val ALBUM = "$ALBUM_BASE/{id}"
    const val ARTIST = "$ARTIST_BASE/{id}"
    const val PLAYLIST = "$PLAYLIST_BASE/{id}"

    const val ARG_ID = "id"

    fun album(id: String) = "$ALBUM_BASE/$id"

    fun artist(id: String) = "$ARTIST_BASE/$id"

    fun playlist(id: String) = "$PLAYLIST_BASE/$id"
}
