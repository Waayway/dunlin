package com.vanwaaij.dunlin.backend.rust

import com.vanwaaij.dunlin.domain.PlaySource
import com.vanwaaij.dunlin.domain.PlayerState
import com.vanwaaij.dunlin.domain.QueueItem
import uniffi.dunlin_ffi.PlaySource as FfiPlaySource
import uniffi.dunlin_ffi.PlayerSnapshot as FfiPlayerSnapshot
import uniffi.dunlin_ffi.QueueItem as FfiQueueItem

/**
 * The player snapshot (Rust → Kotlin) and the play source (Kotlin → Rust): the only two
 * shapes that cross the boundary in the *write* direction as more than an id.
 *
 * `contextSource` is not in the snapshot — the core does not echo back what it was asked
 * to play — so [snapshot] takes the last source the adapter sent. That is the field the
 * resume store writes down (phase 9d), and losing it would mean the car could no longer
 * tell an album from a playlist with the same name.
 */
internal object PlayerMapping {

    fun snapshot(snapshot: FfiPlayerSnapshot, contextSource: PlaySource?): PlayerState = PlayerState(
        status = EnumMapping.status(snapshot.status),
        current = snapshot.current?.let(CatalogMapping::track),
        positionMs = snapshot.positionMs.toLong(),
        durationMs = snapshot.durationMs.toLong(),
        shuffle = EnumMapping.shuffle(snapshot.shuffle),
        repeat = EnumMapping.repeat(snapshot.repeat),
        speed = snapshot.speed,
        volumePosition = snapshot.volumePosition,
        sleepTimer = EnumMapping.sleepTimer(snapshot.sleepTimer),
        sleepRemainingSecs = snapshot.sleepRemainingSecs?.toLong(),
        userQueue = snapshot.userQueue.map(::queueItem),
        contextQueue = snapshot.contextQueue.map(::queueItem),
        contextLabel = snapshot.contextLabel,
        contextSource = contextSource,
        error = snapshot.error,
    )

    /**
     * A stopped transport, for the one case where [RustBackend]'s first `player_state()`
     * read cannot be made (the library did not load): the shell renders an idle player
     * rather than no player at all.
     */
    fun idleSnapshot(): FfiPlayerSnapshot = FfiPlayerSnapshot(
        status = uniffi.dunlin_ffi.PlaybackStatus.IDLE,
        current = null,
        positionMs = 0uL,
        durationMs = 0uL,
        shuffle = uniffi.dunlin_ffi.ShuffleMode.OFF,
        repeat = uniffi.dunlin_ffi.RepeatMode.OFF,
        speed = 1.0f,
        volumePosition = DEFAULT_VOLUME_POSITION,
        sleepTimer = uniffi.dunlin_ffi.SleepTimer.Off,
        sleepRemainingSecs = null,
        userQueue = emptyList(),
        contextQueue = emptyList(),
        contextLabel = "",
        error = null,
    )

    /** `app_core::volume::DEFAULT_POSITION`, which is also `PlayerState`'s default. */
    private const val DEFAULT_VOLUME_POSITION = 0.7f

    fun queueItem(item: FfiQueueItem): QueueItem = QueueItem(
        entryId = item.entryId,
        track = CatalogMapping.track(item.track),
        origin = EnumMapping.queueOrigin(item.origin),
    )

    fun playSource(source: PlaySource): FfiPlaySource = when (source) {
        is PlaySource.SingleTrack -> FfiPlaySource.SingleTrack(source.id.value)
        is PlaySource.Album -> FfiPlaySource.Album(source.id.value, source.startAt?.value)
        is PlaySource.Playlist -> FfiPlaySource.Playlist(source.id.value, source.startAt?.value)
        is PlaySource.ArtistTopTracks ->
            FfiPlaySource.ArtistTopTracks(source.id.value, source.startAt?.value)

        is PlaySource.Tracks ->
            FfiPlaySource.Tracks(source.ids.map { it.value }, source.label, source.startAt?.value)
    }
}
