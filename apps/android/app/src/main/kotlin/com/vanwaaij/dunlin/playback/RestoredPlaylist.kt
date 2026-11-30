package com.vanwaaij.dunlin.playback

import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.SimpleBasePlayer
import androidx.media3.common.util.UnstableApi
import com.vanwaaij.dunlin.resume.ResumeSession

/**
 * The stored queue as Media3 items — built from the resume store alone, with no backend
 * call and no network, which is the whole point of storing the metadata snapshot. This is
 * what Android Auto shows before anything has started playing, and what
 * `onPlaybackResumption` hands back.
 */
@UnstableApi
internal object RestoredPlaylist {

    fun of(session: ResumeSession): List<SimpleBasePlayer.MediaItemData> =
        mediaItems(session).mapIndexed { index, mediaItem ->
            SimpleBasePlayer.MediaItemData.Builder(uid(index))
                .setMediaItem(mediaItem)
                .setMediaMetadata(mediaItem.mediaMetadata)
                .setDurationUs(
                    session.queue[index].durationMs.takeIf { it > 0 }?.times(1000) ?: C.TIME_UNSET,
                )
                .setIsSeekable(true)
                .setIsDynamic(false)
                .build()
        }

    /** The plain `MediaItem` list, which is what `MediaItemsWithStartPosition` wants. */
    fun mediaItems(session: ResumeSession): List<MediaItem> = session.queue.map { track ->
        MediaItems.resumeTrack(track, MediaIds.encode(MediaNode.Track(track.trackId, null)))
    }

    private fun uid(index: Int) = "restored-$index"
}
