package com.vanwaaij.dunlin.playback

/** A node in the browse tree Android Auto walks. */
sealed interface MediaNode {

    data object Root : MediaNode

    /** The root Android Auto and the system ask for with `EXTRA_RECENT`. */
    data object Recent : MediaNode

    data object Playlists : MediaNode

    data object Albums : MediaNode

    data object Favorites : MediaNode

    data object Search : MediaNode

    data class Playlist(val id: String) : MediaNode

    data class Album(val id: String) : MediaNode

    /** A playable leaf. [parent] decides what a tap plays: the album, the playlist, or the one track. */
    data class Track(val id: String, val parent: MediaNode?) : MediaNode
}

/**
 * The media ids the browse tree uses, as a pure codec: Android Auto hands back exactly the
 * string we gave it, so `onGetItem` / `onPlayFromMediaId` / `onAddMediaItems` have to be
 * able to read it. Being pure is the point — `MediaIdsTest` covers every node without a
 * device.
 *
 * ```
 * root                              album/<albumId>
 * recent                            playlist/<playlistId>
 * node/playlists                    album/<albumId>/track/<trackId>
 * node/albums                       playlist/<playlistId>/track/<trackId>
 * node/favorites                    favorites/track/<trackId>
 * node/search                       track/<trackId>
 * ```
 */
object MediaIds {

    const val ROOT = "root"
    const val RECENT = "recent"

    fun encode(node: MediaNode): String = when (node) {
        MediaNode.Root -> ROOT
        MediaNode.Recent -> RECENT
        MediaNode.Playlists -> "node/playlists"
        MediaNode.Albums -> "node/albums"
        MediaNode.Favorites -> "node/favorites"
        MediaNode.Search -> "node/search"
        is MediaNode.Playlist -> "playlist/${esc(node.id)}"
        is MediaNode.Album -> "album/${esc(node.id)}"
        is MediaNode.Track -> when (val parent = node.parent) {
            is MediaNode.Album -> "album/${esc(parent.id)}/track/${esc(node.id)}"
            is MediaNode.Playlist -> "playlist/${esc(parent.id)}/track/${esc(node.id)}"
            MediaNode.Favorites -> "favorites/track/${esc(node.id)}"
            else -> "track/${esc(node.id)}"
        }
    }

    /** Null for an id this app never produced. */
    fun decode(mediaId: String): MediaNode? {
        val parts = mediaId.split('/')
        return when {
            mediaId == ROOT -> MediaNode.Root
            mediaId == RECENT -> MediaNode.Recent
            mediaId == "node/playlists" -> MediaNode.Playlists
            mediaId == "node/albums" -> MediaNode.Albums
            mediaId == "node/favorites" -> MediaNode.Favorites
            mediaId == "node/search" -> MediaNode.Search
            parts.size == 2 && parts[0] == "album" -> MediaNode.Album(unesc(parts[1]))
            parts.size == 2 && parts[0] == "playlist" -> MediaNode.Playlist(unesc(parts[1]))
            parts.size == 2 && parts[0] == "track" -> MediaNode.Track(unesc(parts[1]), null)
            parts.size == 3 && parts[0] == "favorites" && parts[1] == "track" ->
                MediaNode.Track(unesc(parts[2]), MediaNode.Favorites)
            parts.size == 4 && parts[0] == "album" && parts[2] == "track" ->
                MediaNode.Track(unesc(parts[3]), MediaNode.Album(unesc(parts[1])))
            parts.size == 4 && parts[0] == "playlist" && parts[2] == "track" ->
                MediaNode.Track(unesc(parts[3]), MediaNode.Playlist(unesc(parts[1])))
            else -> null
        }
    }

    /** TIDAL ids carry no slash today; escaping one costs nothing and cannot surprise later. */
    private fun esc(id: String) = id.replace("%", "%25").replace("/", "%2F")

    private fun unesc(id: String) = id.replace("%2F", "/").replace("%25", "%")
}
