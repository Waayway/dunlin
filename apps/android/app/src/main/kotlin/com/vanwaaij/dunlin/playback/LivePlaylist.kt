package com.vanwaaij.dunlin.playback

import androidx.media3.common.C
import androidx.media3.common.SimpleBasePlayer
import androidx.media3.common.util.UnstableApi
import com.vanwaaij.dunlin.domain.PlayerState

/**
 * The live queue as Media3's playlist: `[current] + userQueue + contextQueue`, which is
 * the order the app itself plays them in, so "skip to queue item" in the car lines up with
 * the Queue screen on the phone.
 *
 * The uid is the queue entry id (and `current` for the playing track), not the track id:
 * the same track may legitimately appear twice and Media3 rejects a playlist with
 * duplicate uids.
 */
@UnstableApi
internal object LivePlaylist {

    fun of(state: PlayerState): List<SimpleBasePlayer.MediaItemData> {
        val current = state.current ?: return emptyList()
        return buildList {
            add(
                item(
                    uid = CURRENT_UID,
                    mediaId = MediaIds.encode(MediaNode.Track(current.id.value, null)),
                    track = current,
                ),
            )
            state.userQueue.forEach { entry ->
                add(
                    item(
                        uid = entry.entryId,
                        mediaId = MediaIds.encode(MediaNode.Track(entry.track.id.value, null)),
                        track = entry.track,
                    ),
                )
            }
            state.contextQueue.forEach { entry ->
                add(
                    item(
                        uid = entry.entryId,
                        mediaId = MediaIds.encode(MediaNode.Track(entry.track.id.value, null)),
                        track = entry.track,
                    ),
                )
            }
        }
    }

    /** The same order as [of], as plain ids — pure, so the queue order is unit-tested. */
    fun trackIds(state: PlayerState): List<String> {
        val current = state.current ?: return emptyList()
        return listOf(current.id.value) +
            state.userQueue.map { it.track.id.value } +
            state.contextQueue.map { it.track.id.value }
    }

    private fun item(
        uid: String,
        mediaId: String,
        track: com.vanwaaij.dunlin.domain.Track,
    ): SimpleBasePlayer.MediaItemData {
        val mediaItem = MediaItems.track(track, mediaId)
        return SimpleBasePlayer.MediaItemData.Builder(uid)
            .setMediaItem(mediaItem)
            .setMediaMetadata(mediaItem.mediaMetadata)
            .setDurationUs(if (track.durationMs > 0) track.durationMs * 1000 else C.TIME_UNSET)
            .setIsSeekable(true)
            .setIsDynamic(false)
            .build()
    }

    const val CURRENT_UID = "current"
}
