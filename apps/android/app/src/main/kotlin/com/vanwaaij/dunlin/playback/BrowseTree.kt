package com.vanwaaij.dunlin.playback

import androidx.media3.common.MediaItem
import com.vanwaaij.dunlin.backend.Backend
import com.vanwaaij.dunlin.backend.valueOrNull
import com.vanwaaij.dunlin.car.CarLog
import com.vanwaaij.dunlin.domain.AlbumId
import com.vanwaaij.dunlin.domain.PlaySource
import com.vanwaaij.dunlin.domain.PlaylistId
import com.vanwaaij.dunlin.resume.ResumeStore

/**
 * The content library Android Auto, Assistant and the system resumption notification
 * browse. It is a thin read over the existing [Backend] — the same `library()`,
 * `album()`, `playlist()` and `search()` the phone screens use — so there is no second
 * catalogue to keep in step.
 *
 * Shape (deliberately shallow; a car screen is not a phone screen):
 *
 * ```
 * root ── Recent      -> the one item from the resume store, playable
 *      ├─ Playlists   -> playlist/<id>   browsable + playable
 *      ├─ Albums      -> album/<id>      browsable + playable
 *      ├─ Favourites  -> favourite tracks, playable
 *      └─ Search      -> an empty folder; the car's voice/search box drives onSearch
 * ```
 */
class BrowseTree(
    private val backend: Backend,
    private val store: ResumeStore,
    private val log: CarLog = CarLog.None,
) {

    suspend fun children(node: MediaNode): List<MediaItem> = when (node) {
        MediaNode.Root -> listOf(
            MediaItems.folder(MediaNode.Recent, "Recent"),
            MediaItems.folder(MediaNode.Playlists, "Playlists"),
            MediaItems.folder(MediaNode.Albums, "Albums"),
            MediaItems.folder(MediaNode.Favorites, "Favourites"),
            MediaItems.folder(MediaNode.Search, "Search"),
        )

        // The resumption root: exactly one playable item, the most recently played one.
        MediaNode.Recent -> listOfNotNull(recentItem())

        MediaNode.Playlists -> library()?.playlists?.map(MediaItems::playlist).orEmpty()

        MediaNode.Albums -> library()?.albums?.map(MediaItems::album).orEmpty()

        MediaNode.Favorites -> library()?.favoriteTracks?.map { track ->
            MediaItems.track(track, MediaIds.encode(MediaNode.Track(track.id.value, MediaNode.Favorites)))
        }.orEmpty()

        MediaNode.Search -> emptyList()

        is MediaNode.Album -> backend.album(AlbumId(node.id)).valueOrNull()?.tracks?.map { track ->
            MediaItems.track(track, MediaIds.encode(MediaNode.Track(track.id.value, node)))
        }.orEmpty()

        is MediaNode.Playlist -> backend.playlist(PlaylistId(node.id)).valueOrNull()?.tracks?.map { track ->
            MediaItems.track(track, MediaIds.encode(MediaNode.Track(track.id.value, node)))
        }.orEmpty()

        is MediaNode.Track -> emptyList()
    }

    /**
     * The single playable child of [MediaNode.Recent]: built from the resume store, so it
     * works with no network and before the backend has loaded anything.
     */
    suspend fun recentItem(): MediaItem? {
        val track = store.read()?.current ?: return null
        return MediaItems.resumeTrack(track, MediaIds.encode(MediaNode.Track(track.trackId, null)))
    }

    suspend fun item(node: MediaNode): MediaItem? = when (node) {
        is MediaNode.Track -> if (node.parent == null) {
            recentItem() ?: trackItem(node)
        } else {
            trackItem(node)
        }

        is MediaNode.Album -> library()?.albums?.firstOrNull { it.id.value == node.id }?.let(MediaItems::album)

        is MediaNode.Playlist ->
            library()?.playlists?.firstOrNull { it.id.value == node.id }?.let(MediaItems::playlist)

        MediaNode.Root -> MediaItems.folder(MediaNode.Root, "Dunlin")
        MediaNode.Recent -> MediaItems.folder(MediaNode.Recent, "Recent")
        MediaNode.Playlists -> MediaItems.folder(MediaNode.Playlists, "Playlists")
        MediaNode.Albums -> MediaItems.folder(MediaNode.Albums, "Albums")
        MediaNode.Favorites -> MediaItems.folder(MediaNode.Favorites, "Favourites")
        MediaNode.Search -> MediaItems.folder(MediaNode.Search, "Search")
    }

    /** Voice "play X" and the car's search box both land here. */
    suspend fun search(query: String): List<MediaItem> {
        val results = backend.search(query).valueOrNull() ?: return emptyList()
        log.log("browse: search \"$query\" -> ${results.tracks.size} tracks, ${results.albums.size} albums")
        return results.tracks.map { track ->
            MediaItems.track(track, MediaIds.encode(MediaNode.Track(track.id.value, null)))
        } + results.albums.map(MediaItems::album) + results.playlists.map(MediaItems::playlist)
    }

    /** What a tap or a voice request on [node] should play; see [BrowseSources]. */
    fun playSource(node: MediaNode): PlaySource? = BrowseSources.of(node)

    private suspend fun trackItem(node: MediaNode.Track): MediaItem? {
        val tracks = when (val parent = node.parent) {
            is MediaNode.Album -> backend.album(AlbumId(parent.id)).valueOrNull()?.tracks
            is MediaNode.Playlist -> backend.playlist(PlaylistId(parent.id)).valueOrNull()?.tracks
            else -> library()?.favoriteTracks
        }
        val track = tracks?.firstOrNull { it.id.value == node.id } ?: return null
        return MediaItems.track(track, MediaIds.encode(node))
    }

    private suspend fun library() = backend.library().valueOrNull()
}
