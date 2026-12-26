package com.vanwaaij.dunlin.backend.rust

import com.vanwaaij.dunlin.domain.AudioCacheLimit
import com.vanwaaij.dunlin.domain.BufferAhead
import com.vanwaaij.dunlin.domain.PlaybackStatus
import com.vanwaaij.dunlin.domain.Quality
import com.vanwaaij.dunlin.domain.QueueOrigin
import com.vanwaaij.dunlin.domain.RepeatMode
import com.vanwaaij.dunlin.domain.ShuffleMode
import com.vanwaaij.dunlin.domain.SleepTimer
import uniffi.dunlin_ffi.AudioCacheLimit as FfiAudioCacheLimit
import uniffi.dunlin_ffi.BufferAhead as FfiBufferAhead
import uniffi.dunlin_ffi.PlaybackStatus as FfiPlaybackStatus
import uniffi.dunlin_ffi.Quality as FfiQuality
import uniffi.dunlin_ffi.QueueOrigin as FfiQueueOrigin
import uniffi.dunlin_ffi.RepeatMode as FfiRepeatMode
import uniffi.dunlin_ffi.ShuffleMode as FfiShuffleMode
import uniffi.dunlin_ffi.SleepTimer as FfiSleepTimer

/**
 * The small enums, both ways. Pure functions over values: no `DunlinCore`, no Android, no
 * coroutines, so every one of them is unit-tested on the JVM without a native library.
 *
 * All four are exhaustive `when`s with no `else`, which is the point: adding a variant on
 * the Rust side stops this file from compiling instead of silently falling into a default.
 */
internal object EnumMapping {

    fun quality(quality: FfiQuality): Quality = when (quality) {
        FfiQuality.NORMAL -> Quality.Normal
        FfiQuality.HIGH -> Quality.High
        FfiQuality.LOSSLESS -> Quality.Lossless
        FfiQuality.HI_RES -> Quality.HiRes
    }

    fun quality(quality: Quality): FfiQuality = when (quality) {
        Quality.Normal -> FfiQuality.NORMAL
        Quality.High -> FfiQuality.HIGH
        Quality.Lossless -> FfiQuality.LOSSLESS
        Quality.HiRes -> FfiQuality.HI_RES
    }

    fun status(status: FfiPlaybackStatus): PlaybackStatus = when (status) {
        FfiPlaybackStatus.IDLE -> PlaybackStatus.Idle
        FfiPlaybackStatus.PLAYING -> PlaybackStatus.Playing
        FfiPlaybackStatus.PAUSED -> PlaybackStatus.Paused
        FfiPlaybackStatus.BUFFERING -> PlaybackStatus.Buffering
    }

    fun shuffle(mode: FfiShuffleMode): ShuffleMode = when (mode) {
        FfiShuffleMode.OFF -> ShuffleMode.Off
        FfiShuffleMode.TRACKS -> ShuffleMode.Tracks
        FfiShuffleMode.ALBUM_RUNS -> ShuffleMode.AlbumRuns
        FfiShuffleMode.ARTIST_RUNS -> ShuffleMode.ArtistRuns
    }

    fun shuffle(mode: ShuffleMode): FfiShuffleMode = when (mode) {
        ShuffleMode.Off -> FfiShuffleMode.OFF
        ShuffleMode.Tracks -> FfiShuffleMode.TRACKS
        ShuffleMode.AlbumRuns -> FfiShuffleMode.ALBUM_RUNS
        ShuffleMode.ArtistRuns -> FfiShuffleMode.ARTIST_RUNS
    }

    fun repeat(mode: FfiRepeatMode): RepeatMode = when (mode) {
        FfiRepeatMode.OFF -> RepeatMode.Off
        FfiRepeatMode.ALL -> RepeatMode.All
        FfiRepeatMode.ONE -> RepeatMode.One
    }

    fun repeat(mode: RepeatMode): FfiRepeatMode = when (mode) {
        RepeatMode.Off -> FfiRepeatMode.OFF
        RepeatMode.All -> FfiRepeatMode.ALL
        RepeatMode.One -> FfiRepeatMode.ONE
    }

    fun sleepTimer(timer: FfiSleepTimer): SleepTimer = when (timer) {
        FfiSleepTimer.Off -> SleepTimer.Off
        is FfiSleepTimer.After -> SleepTimer.After(timer.minutes.toInt())
        FfiSleepTimer.EndOfTrack -> SleepTimer.EndOfTrack
    }

    fun sleepTimer(timer: SleepTimer): FfiSleepTimer = when (timer) {
        SleepTimer.Off -> FfiSleepTimer.Off
        is SleepTimer.After -> FfiSleepTimer.After(timer.minutes.toUInt())
        SleepTimer.EndOfTrack -> FfiSleepTimer.EndOfTrack
    }

    fun bufferAhead(ahead: FfiBufferAhead): BufferAhead = when (ahead) {
        FfiBufferAhead.STANDARD -> BufferAhead.Standard
        FfiBufferAhead.LONG -> BufferAhead.Long
    }

    fun bufferAhead(ahead: BufferAhead): FfiBufferAhead = when (ahead) {
        BufferAhead.Standard -> FfiBufferAhead.STANDARD
        BufferAhead.Long -> FfiBufferAhead.LONG
    }

    fun audioCacheLimit(limit: FfiAudioCacheLimit): AudioCacheLimit = when (limit) {
        FfiAudioCacheLimit.ONE_GB -> AudioCacheLimit.OneGb
        FfiAudioCacheLimit.FIVE_GB -> AudioCacheLimit.FiveGb
        FfiAudioCacheLimit.TEN_GB -> AudioCacheLimit.TenGb
        FfiAudioCacheLimit.TWENTY_GB -> AudioCacheLimit.TwentyGb
    }

    fun audioCacheLimit(limit: AudioCacheLimit): FfiAudioCacheLimit = when (limit) {
        AudioCacheLimit.OneGb -> FfiAudioCacheLimit.ONE_GB
        AudioCacheLimit.FiveGb -> FfiAudioCacheLimit.FIVE_GB
        AudioCacheLimit.TenGb -> FfiAudioCacheLimit.TEN_GB
        AudioCacheLimit.TwentyGb -> FfiAudioCacheLimit.TWENTY_GB
    }

    /** F-17. Only read off a snapshot, never written, so there is no reverse direction. */
    fun queueOrigin(origin: FfiQueueOrigin): QueueOrigin = when (origin) {
        FfiQueueOrigin.CONTEXT -> QueueOrigin.Context
        FfiQueueOrigin.USER -> QueueOrigin.User
        FfiQueueOrigin.AUTOPLAY -> QueueOrigin.Autoplay
    }
}
