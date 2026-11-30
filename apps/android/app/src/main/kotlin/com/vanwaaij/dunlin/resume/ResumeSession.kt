package com.vanwaaij.dunlin.resume

import com.vanwaaij.dunlin.domain.RepeatMode
import com.vanwaaij.dunlin.domain.ShuffleMode

/**
 * What a resume request needs, with no network and no backend call: enough metadata to
 * draw the car display and the notification from disk alone.
 *
 * Plain Kotlin on purpose — this is the type the Rust core will own later, and it is what
 * the JVM tests round-trip through [ResumeCodec].
 */
data class ResumeTrack(
    val trackId: String,
    val title: String,
    val artist: String,
    val album: String,
    /** Kept so "radio from the last track" has an artist to start from. */
    val artistId: String,
    /** Kept so "last album from its beginning" works without a catalogue call. */
    val albumId: String,
    val durationMs: Long,
    /** A remote URL or a cached `file://` path; null when the backend has no artwork. */
    val artworkUri: String?,
    /** True for a track the user queued by hand, false for the context's own tracks. */
    val fromUserQueue: Boolean,
)

/** Where the queue came from, so "last playlist or album from its beginning" has an id. */
enum class ResumeContextKind { None, Album, Playlist, Artist, Radio, Tracks }

data class ResumeContext(
    val kind: ResumeContextKind,
    val id: String,
    val label: String,
) {
    companion object {
        val None = ResumeContext(ResumeContextKind.None, "", "")
    }
}

/**
 * One stored listening session. [currentIndex] points into [queue]; the user queue is
 * carried inside the flat list by [ResumeTrack.fromUserQueue], which is how the
 * user-queue/context split survives a round trip through one list.
 */
data class ResumeSession(
    val queue: List<ResumeTrack>,
    val currentIndex: Int,
    val positionMs: Long,
    val shuffle: ShuffleMode,
    val repeat: RepeatMode,
    val lastPlayedAtEpochMs: Long,
    val context: ResumeContext,
) {
    val current: ResumeTrack? get() = queue.getOrNull(currentIndex)

    val isEmpty: Boolean get() = queue.isEmpty()
}
