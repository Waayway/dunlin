package com.vanwaaij.dunlin.playback

import androidx.core.net.toUri
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import com.vanwaaij.dunlin.domain.Album
import com.vanwaaij.dunlin.domain.Playlist
import com.vanwaaij.dunlin.domain.Track
import com.vanwaaij.dunlin.resume.ResumeTrack

/**
 * Domain types turned into the `MediaItem`s the car display, the notification and the lock
 * screen read. One file, so there is exactly one answer to "where does the title in the
 * car come from".
 *
 * Every playable item carries title, artist, album, duration and an artwork URI when the
 * backend has one; a browsable item carries a title and `isBrowsable`. Both flags are
 * always set explicitly: Android Auto hides an item whose `isPlayable`/`isBrowsable` it
 * cannot determine.
 */
object MediaItems {

    fun track(track: Track, mediaId: String): MediaItem =
        playable(
            mediaId = mediaId,
            title = track.title,
            artist = track.artistName,
            album = track.albumTitle,
            durationMs = track.durationMs,
            artworkUri = track.coverUrl,
        )

    /** The resume item, built from the store alone — no backend call, no network. */
    fun resumeTrack(track: ResumeTrack, mediaId: String): MediaItem =
        playable(
            mediaId = mediaId,
            title = track.title,
            artist = track.artist,
            album = track.album,
            durationMs = track.durationMs,
            artworkUri = track.artworkUri,
        )

    fun album(album: Album): MediaItem =
        browsable(
            mediaId = MediaIds.encode(MediaNode.Album(album.id.value)),
            title = album.title,
            subtitle = album.artistName,
            artworkUri = album.coverUrl,
            mediaType = MediaMetadata.MEDIA_TYPE_ALBUM,
            playable = true,
        )

    fun playlist(playlist: Playlist): MediaItem =
        browsable(
            mediaId = MediaIds.encode(MediaNode.Playlist(playlist.id.value)),
            title = playlist.title,
            subtitle = playlist.creatorName,
            artworkUri = playlist.coverUrl ?: playlist.mosaicCoverUrls.firstOrNull(),
            mediaType = MediaMetadata.MEDIA_TYPE_PLAYLIST,
            playable = true,
        )

    /** A tab in the car's browse tree: browsable, not playable. */
    fun folder(node: MediaNode, title: String): MediaItem =
        browsable(
            mediaId = MediaIds.encode(node),
            title = title,
            subtitle = null,
            artworkUri = null,
            mediaType = MediaMetadata.MEDIA_TYPE_FOLDER_MIXED,
            playable = false,
        )

    private fun playable(
        mediaId: String,
        title: String,
        artist: String,
        album: String,
        durationMs: Long,
        artworkUri: String?,
    ): MediaItem = MediaItem.Builder()
        .setMediaId(mediaId)
        .setMediaMetadata(
            MediaMetadata.Builder()
                .setTitle(title)
                .setDisplayTitle(title)
                .setArtist(artist)
                .setSubtitle(artist)
                .setAlbumTitle(album)
                .setDurationMs(durationMs)
                .setArtworkUri(artworkUri?.toUri())
                .setMediaType(MediaMetadata.MEDIA_TYPE_MUSIC)
                .setIsBrowsable(false)
                .setIsPlayable(true)
                .build(),
        )
        .build()

    private fun browsable(
        mediaId: String,
        title: String,
        subtitle: String?,
        artworkUri: String?,
        mediaType: Int,
        playable: Boolean,
    ): MediaItem = MediaItem.Builder()
        .setMediaId(mediaId)
        .setMediaMetadata(
            MediaMetadata.Builder()
                .setTitle(title)
                .setDisplayTitle(title)
                .setSubtitle(subtitle)
                .setArtist(subtitle)
                .setArtworkUri(artworkUri?.toUri())
                .setMediaType(mediaType)
                .setIsBrowsable(true)
                .setIsPlayable(playable)
                .build(),
        )
        .build()
}
