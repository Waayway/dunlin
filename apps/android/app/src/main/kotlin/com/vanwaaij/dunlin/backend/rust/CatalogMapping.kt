package com.vanwaaij.dunlin.backend.rust

import com.vanwaaij.dunlin.domain.Album
import com.vanwaaij.dunlin.domain.AlbumDetail
import com.vanwaaij.dunlin.domain.AlbumId
import com.vanwaaij.dunlin.domain.Artist
import com.vanwaaij.dunlin.domain.ArtistDetail
import com.vanwaaij.dunlin.domain.ArtistId
import com.vanwaaij.dunlin.domain.HistoryEntry
import com.vanwaaij.dunlin.domain.HomeFeed
import com.vanwaaij.dunlin.domain.HomeItem
import com.vanwaaij.dunlin.domain.Library
import com.vanwaaij.dunlin.domain.Lyrics
import com.vanwaaij.dunlin.domain.LyricsLine
import com.vanwaaij.dunlin.domain.Playlist
import com.vanwaaij.dunlin.domain.PlaylistDetail
import com.vanwaaij.dunlin.domain.PlaylistId
import com.vanwaaij.dunlin.domain.SearchResults
import com.vanwaaij.dunlin.domain.Shelf
import com.vanwaaij.dunlin.domain.Track
import com.vanwaaij.dunlin.domain.TrackId
import uniffi.dunlin_ffi.Album as FfiAlbum
import uniffi.dunlin_ffi.AlbumDetail as FfiAlbumDetail
import uniffi.dunlin_ffi.Artist as FfiArtist
import uniffi.dunlin_ffi.ArtistDetail as FfiArtistDetail
import uniffi.dunlin_ffi.HistoryEntry as FfiHistoryEntry
import uniffi.dunlin_ffi.HomeFeed as FfiHomeFeed
import uniffi.dunlin_ffi.HomeItem as FfiHomeItem
import uniffi.dunlin_ffi.LibraryPage as FfiLibraryPage
import uniffi.dunlin_ffi.Lyrics as FfiLyrics
import uniffi.dunlin_ffi.LyricsLine as FfiLyricsLine
import uniffi.dunlin_ffi.Playlist as FfiPlaylist
import uniffi.dunlin_ffi.PlaylistDetail as FfiPlaylistDetail
import uniffi.dunlin_ffi.SearchResults as FfiSearchResults
import uniffi.dunlin_ffi.Shelf as FfiShelf
import uniffi.dunlin_ffi.Track as FfiTrack

/**
 * The catalogue records, Rust → Kotlin. One direction only: nothing in the app sends a
 * catalogue record *to* the core, it sends ids and a [com.vanwaaij.dunlin.domain.PlaySource].
 *
 * Three things happen here and nowhere else:
 * - unsigned widths become Kotlin's (`UInt`/`ULong` → `Int`/`Long`), which is what the
 *   generated bindings hand over and what every screen expects;
 * - plain `String` ids become the `TrackId`/`AlbumId`/`ArtistId`/`PlaylistId` value
 *   classes, so a screen cannot pass an album id where a track id belongs;
 * - the two fields whose Kotlin names differ from the generated ones (`ai` →
 *   `isAiGenerated`, `explicit` → `isExplicit`, `synced` → `isSynced`) are renamed.
 *
 * `isFavorite` is deliberately not set: the core does not send it. [FavoriteMarks] fills
 * it from the library snapshot.
 */
internal object CatalogMapping {

    fun track(track: FfiTrack): Track = Track(
        id = TrackId(track.id),
        title = track.title,
        artistName = track.artistName,
        artistId = ArtistId(track.artistId),
        albumTitle = track.albumTitle,
        albumId = AlbumId(track.albumId),
        durationMs = track.durationMs.toLong(),
        quality = EnumMapping.quality(track.quality),
        trackNumber = track.trackNumber.toInt(),
        discNumber = track.discNumber.toInt(),
        popularity = track.popularity.toInt(),
        isExplicit = track.explicit,
        isAiGenerated = track.ai,
        addedAtEpochSecond = track.addedAtUnix?.toLong(),
        releaseYear = track.releaseYear?.toInt(),
        coverUrl = track.coverUrl,
    )

    fun album(album: FfiAlbum): Album = Album(
        id = AlbumId(album.id),
        title = album.title,
        artistName = album.artistName,
        artistId = ArtistId(album.artistId),
        year = album.releaseYear?.toInt(),
        trackCount = album.trackCount.toInt(),
        quality = EnumMapping.quality(album.quality),
        isExplicit = album.explicit,
        isAiGenerated = album.ai,
        coverUrl = album.coverUrl,
    )

    fun artist(artist: FfiArtist): Artist = Artist(
        id = ArtistId(artist.id),
        name = artist.name,
        pictureUrl = artist.pictureUrl,
    )

    fun playlist(playlist: FfiPlaylist): Playlist = Playlist(
        id = PlaylistId(playlist.id),
        title = playlist.title,
        creatorName = playlist.creatorName,
        trackCount = playlist.trackCount.toInt(),
        description = playlist.description,
        coverUrl = playlist.coverUrl,
    )

    fun albumDetail(detail: FfiAlbumDetail): AlbumDetail = AlbumDetail(
        album = album(detail.album),
        tracks = detail.tracks.map(::track),
    )

    fun artistDetail(detail: FfiArtistDetail): ArtistDetail = ArtistDetail(
        artist = artist(detail.artist),
        topTracks = detail.topTracks.map(::track),
        albums = detail.albums.map(::album),
    )

    fun playlistDetail(detail: FfiPlaylistDetail): PlaylistDetail = PlaylistDetail(
        playlist = playlist(detail.playlist),
        tracks = detail.tracks.map(::track),
    )

    fun homeItem(item: FfiHomeItem): HomeItem = when (item) {
        is FfiHomeItem.Album -> HomeItem.AlbumItem(album(item.album))
        is FfiHomeItem.Playlist -> HomeItem.PlaylistItem(playlist(item.playlist))
        is FfiHomeItem.Artist -> HomeItem.ArtistItem(artist(item.artist))
    }

    fun shelf(shelf: FfiShelf): Shelf = Shelf(
        id = shelf.id,
        title = shelf.title,
        items = shelf.items.map(::homeItem),
        isRecommendation = shelf.isRecommendation,
    )

    fun homeFeed(feed: FfiHomeFeed): HomeFeed = HomeFeed(shelves = feed.shelves.map(::shelf))

    /**
     * `playlists` stays empty: the core's `SearchResults` has tracks, albums and artists
     * only. The search screen already tolerates an empty section.
     */
    fun searchResults(results: FfiSearchResults): SearchResults = SearchResults(
        query = results.query,
        tracks = results.tracks.map(::track),
        albums = results.albums.map(::album),
        artists = results.artists.map(::artist),
        playlists = emptyList(),
    )

    /** `LibraryPage` → `Library`: the same four lists in the same order, renamed. */
    fun library(page: FfiLibraryPage): Library = Library(
        favoriteTracks = page.favoriteTracks.map(::track),
        albums = page.albums.map(::album),
        artists = page.artists.map(::artist),
        playlists = page.playlists.map(::playlist),
    )

    /** The core's row `id` is dropped: nothing in the app deletes a single history row. */
    fun historyEntry(entry: FfiHistoryEntry): HistoryEntry = HistoryEntry(
        track = track(entry.track),
        playedAtEpochSecond = entry.playedAtUnix.toLong(),
        listenedSecs = entry.listenedSecs.toLong(),
    )

    fun lyrics(lyrics: FfiLyrics): Lyrics = Lyrics(
        trackId = TrackId(lyrics.trackId),
        lines = lyrics.lines.map(::lyricsLine),
        isSynced = lyrics.synced,
        provider = lyrics.provider,
    )

    private fun lyricsLine(line: FfiLyricsLine): LyricsLine =
        LyricsLine(atMs = line.atMs?.toLong(), text = line.text)
}
