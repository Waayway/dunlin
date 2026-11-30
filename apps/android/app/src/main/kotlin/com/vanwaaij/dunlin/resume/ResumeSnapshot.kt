package com.vanwaaij.dunlin.resume

import com.vanwaaij.dunlin.domain.PlaySource
import com.vanwaaij.dunlin.domain.PlaybackStatus
import com.vanwaaij.dunlin.domain.PlayerState
import com.vanwaaij.dunlin.domain.Track

/**
 * Turns the live [PlayerState] into the thing that gets stored. Pure, so the mapping is
 * unit-tested rather than inferred from a device.
 *
 * The flat queue is `[current] + userQueue + contextQueue`, which is also the order the
 * media session publishes, so the stored index is always 0 while the whole queue is
 * stored. The split survives in [ResumeTrack.fromUserQueue].
 */
object ResumeSnapshot {

    fun of(state: PlayerState, nowEpochMs: Long): ResumeSession? {
        val current = state.current ?: return null
        val queue = buildList {
            add(current.toResumeTrack(fromUserQueue = false))
            state.userQueue.forEach { add(it.track.toResumeTrack(fromUserQueue = true)) }
            state.contextQueue.forEach { add(it.track.toResumeTrack(fromUserQueue = false)) }
        }
        return ResumeSession(
            queue = queue,
            currentIndex = 0,
            positionMs = state.positionMs,
            shuffle = state.shuffle,
            repeat = state.repeat,
            lastPlayedAtEpochMs = nowEpochMs,
            context = contextOf(state.contextSource, state.contextLabel),
        )
    }

    /**
     * The context comes from the [PlaySource] the user asked for, which the player keeps
     * on the state — not from the label, which is only a display string and the same for
     * an album and a playlist of the same name.
     */
    fun contextOf(source: PlaySource?, label: String): ResumeContext = when (source) {
        null -> ResumeContext.None
        is PlaySource.Album -> ResumeContext(ResumeContextKind.Album, source.id.value, label)
        is PlaySource.Playlist -> ResumeContext(ResumeContextKind.Playlist, source.id.value, label)
        is PlaySource.ArtistTopTracks -> ResumeContext(ResumeContextKind.Artist, source.id.value, label)
        is PlaySource.SingleTrack -> ResumeContext(ResumeContextKind.Tracks, source.id.value, label)
        is PlaySource.Tracks -> ResumeContext(ResumeContextKind.Tracks, "", label)
    }

    /** True while there is something worth storing: a track, playing or paused. */
    fun isWorthStoring(state: PlayerState): Boolean =
        state.current != null && state.status != PlaybackStatus.Idle

    /** One track's metadata snapshot, also used when a fallback target is resolved. */
    fun trackOf(track: Track, fromUserQueue: Boolean = false): ResumeTrack =
        track.toResumeTrack(fromUserQueue)

    private fun Track.toResumeTrack(fromUserQueue: Boolean) = ResumeTrack(
        trackId = id.value,
        title = title,
        artist = artistName,
        album = albumTitle,
        artistId = artistId.value,
        albumId = albumId.value,
        durationMs = durationMs,
        artworkUri = coverUrl,
        fromUserQueue = fromUserQueue,
    )
}
