package com.vanwaaij.dunlin.backend.rust

import uniffi.dunlin_ffi.AlbumDetail
import uniffi.dunlin_ffi.ArtistDetail
import uniffi.dunlin_ffi.AudioCacheLimit
import uniffi.dunlin_ffi.AudioCacheSettings
import uniffi.dunlin_ffi.AudioCacheUsage
import uniffi.dunlin_ffi.BandKind
import uniffi.dunlin_ffi.BufferAhead
import uniffi.dunlin_ffi.CoreInfo
import uniffi.dunlin_ffi.DunlinCoreInterface
import uniffi.dunlin_ffi.DunlinException
import uniffi.dunlin_ffi.EqEditTarget
import uniffi.dunlin_ffi.EqPoint
import uniffi.dunlin_ffi.EqPreset
import uniffi.dunlin_ffi.EqualizerSettings
import uniffi.dunlin_ffi.HistoryEntry
import uniffi.dunlin_ffi.HomeFeed
import uniffi.dunlin_ffi.LibraryPage
import uniffi.dunlin_ffi.LoginStatus
import uniffi.dunlin_ffi.Lyrics
import uniffi.dunlin_ffi.NetworkStats
import uniffi.dunlin_ffi.NoHandle
import uniffi.dunlin_ffi.OutputInfo
import uniffi.dunlin_ffi.OutputKind
import uniffi.dunlin_ffi.OutputProfile
import uniffi.dunlin_ffi.PlaySource
import uniffi.dunlin_ffi.PlayerListener
import uniffi.dunlin_ffi.PlayerSnapshot
import uniffi.dunlin_ffi.PlaylistDetail
import uniffi.dunlin_ffi.Quality
import uniffi.dunlin_ffi.RepeatMode
import uniffi.dunlin_ffi.SearchResults
import uniffi.dunlin_ffi.ShuffleMode
import uniffi.dunlin_ffi.SinkStats
import uniffi.dunlin_ffi.SleepTimer
import uniffi.dunlin_ffi.SubscriptionHandle

/**
 * A `DunlinCore` with no Rust behind it.
 *
 * [RustBackend] takes the generated *interface*, not the object, exactly so this can
 * exist: the adapter can then be driven end to end on the JVM — the mapping, the error
 * conversion, the favourite marking and the player flow — with no library to load and no
 * ABI to match. What it cannot prove is anything about the library itself, which is the
 * whole point of the owner's `rustfake` stage.
 *
 * [failWith] makes the next call throw, which is how the "nothing throws into the UI"
 * contract gets tested.
 */
internal open class FakeCore(
    var failWith: DunlinException? = null,
    var snapshot: PlayerSnapshot = FfiFixtures.snapshot(error = null),
) : DunlinCoreInterface {

    val calls = mutableListOf<String>()
    var listener: PlayerListener? = null
    var favorites = mutableMapOf<String, Boolean>()
    var played: PlaySource? = null

    private fun <T> answer(name: String, value: T): T {
        calls += name
        failWith?.let { throw it }
        return value
    }

    override suspend fun home(): HomeFeed = answer("home", HomeFeed(listOf(FfiFixtures.mixedShelf())))

    override suspend fun search(query: String): SearchResults =
        answer("search:$query", FfiFixtures.searchResults())

    override suspend fun album(id: String): AlbumDetail =
        answer("album:$id", AlbumDetail(FfiFixtures.album(), listOf(FfiFixtures.track())))

    override suspend fun artist(id: String): ArtistDetail =
        answer("artist:$id", ArtistDetail(FfiFixtures.artist(), listOf(FfiFixtures.track()), listOf(FfiFixtures.album())))

    override suspend fun playlist(id: String): PlaylistDetail =
        answer("playlist:$id", PlaylistDetail(FfiFixtures.playlist(), listOf(FfiFixtures.track())))

    override suspend fun library(): LibraryPage = answer("library", FfiFixtures.library())

    override suspend fun addTracksToPlaylist(playlistId: String, trackIds: List<String>) =
        answer("addTracksToPlaylist:$playlistId:${trackIds.joinToString(",")}", Unit)

    override suspend fun history(): List<HistoryEntry> = answer("history", listOf(FfiFixtures.historyEntry()))

    override suspend fun lyrics(trackId: String): Lyrics = answer("lyrics:$trackId", FfiFixtures.lyrics())

    override suspend fun setFavorite(trackId: String, favorite: Boolean) {
        answer("setFavorite:$trackId=$favorite", Unit)
        favorites[trackId] = favorite
    }

    override fun playerState(): PlayerSnapshot = snapshot

    override fun subscribe(listener: PlayerListener): SubscriptionHandle {
        this.listener = listener
        calls += "subscribe"
        return SubscriptionHandle(NoHandle)
    }

    override suspend fun play(source: PlaySource) {
        answer("play", Unit)
        played = source
    }

    override suspend fun resume() = answer("resume", Unit)

    override suspend fun pause() = answer("pause", Unit)

    override suspend fun seek(positionMs: ULong) = answer("seek:$positionMs", Unit)

    override suspend fun next() = answer("next", Unit)

    override suspend fun previous() = answer("previous", Unit)

    override suspend fun enqueue(trackIds: List<String>) = answer("enqueue:${trackIds.joinToString(",")}", Unit)

    override suspend fun enqueueNext(trackIds: List<String>) =
        answer("enqueueNext:${trackIds.joinToString(",")}", Unit)

    override suspend fun removeFromQueue(entryId: String) = answer("removeFromQueue:$entryId", Unit)

    override suspend fun jumpTo(entryId: String) = answer("jumpTo:$entryId", Unit)

    override suspend fun clearUserQueue() = answer("clearUserQueue", Unit)

    override suspend fun setShuffle(mode: ShuffleMode) = answer("setShuffle:$mode", Unit)

    override suspend fun setRepeat(mode: RepeatMode) = answer("setRepeat:$mode", Unit)

    override suspend fun setVolumePosition(position: Float) = answer("setVolumePosition:$position", Unit)

    override suspend fun setSleepTimer(timer: SleepTimer) = answer("setSleepTimer:$timer", Unit)

    override fun tick(): PlayerSnapshot = snapshot

    override fun loginStatus(): LoginStatus = LoginStatus.LoggedOut

    override suspend fun startLogin() = answer("startLogin", Unit)

    override suspend fun startDeviceLogin() = answer("startDeviceLogin", Unit)

    override suspend fun finishLogin(redirectUrl: String) = answer("finishLogin:$redirectUrl", Unit)

    override suspend fun pollDeviceLogin() = answer("pollDeviceLogin", Unit)

    override suspend fun logout() = answer("logout", Unit)

    override suspend fun restoreSession() = answer("restoreSession", Unit)

    override fun allowAiTracks(): Boolean = false

    override suspend fun setAllowAiTracks(allow: Boolean) = answer("setAllowAiTracks:$allow", Unit)

    override fun bufferAhead(): BufferAhead = BufferAhead.LONG

    override suspend fun setBufferAhead(ahead: BufferAhead) = answer("setBufferAhead:$ahead", Unit)

    override fun quality(): Quality = Quality.HI_RES

    override suspend fun setQuality(quality: Quality) = answer("setQuality:$quality", Unit)

    override fun autoplay(): Boolean = true

    override suspend fun setAutoplay(enabled: Boolean) = answer("setAutoplay:$enabled", Unit)

    override fun audioCache(): AudioCacheSettings = AudioCacheSettings(enabled = false, limit = AudioCacheLimit.FIVE_GB)

    override suspend fun setAudioCache(settings: AudioCacheSettings) = answer("setAudioCache:$settings", Unit)

    override fun audioCacheUsage(): AudioCacheUsage =
        AudioCacheUsage(usageBytes = 0uL, entryCount = 0uL, hits = 0uL, misses = 0uL)

    override suspend fun clearAudioCache() = answer("clearAudioCache", Unit)

    var crossfadeSecsSetting: UByte = 0u

    override fun crossfadeSecs(): UByte = crossfadeSecsSetting

    override suspend fun setCrossfadeSecs(secs: UByte) =
        answer("setCrossfadeSecs:$secs", Unit).also { crossfadeSecsSetting = secs }

    override suspend fun setSpeed(speed: Float) = answer("setSpeed:$speed", Unit)

    // ---- labels and formatting (F-12/F-16) ----

    override fun qualityLabel(quality: Quality): String = when (quality) {
        Quality.NORMAL -> "AAC"
        Quality.HIGH -> "AAC+"
        Quality.LOSSLESS -> "FLAC"
        Quality.HI_RES -> "HI-RES"
    }

    override fun audioCacheLimitLabel(limit: AudioCacheLimit): String = when (limit) {
        AudioCacheLimit.ONE_GB -> "1 GB"
        AudioCacheLimit.FIVE_GB -> "5 GB"
        AudioCacheLimit.TEN_GB -> "10 GB"
        AudioCacheLimit.TWENTY_GB -> "20 GB"
    }

    override fun bufferAheadLabel(ahead: BufferAhead): String = when (ahead) {
        BufferAhead.STANDARD -> "Standard"
        BufferAhead.LONG -> "Long"
    }

    override fun bandKindLabel(kind: BandKind): String = when (kind) {
        BandKind.PEAK -> "Peak"
        BandKind.LOW_SHELF -> "Low shelf"
        BandKind.HIGH_SHELF -> "High shelf"
        BandKind.LOW_PASS -> "Low-pass"
        BandKind.HIGH_PASS -> "High-pass"
    }

    override fun bandKindUsesGain(kind: BandKind): Boolean = when (kind) {
        BandKind.PEAK, BandKind.LOW_SHELF, BandKind.HIGH_SHELF -> true
        BandKind.LOW_PASS, BandKind.HIGH_PASS -> false
    }

    override fun eqPresetLabel(preset: EqPreset): String = when (preset) {
        EqPreset.FLAT -> "Flat"
        EqPreset.BASS -> "Bass"
        EqPreset.VOCAL -> "Vocal"
        EqPreset.ACOUSTIC -> "Acoustic"
        EqPreset.ROCK -> "Rock"
        EqPreset.CLASSICAL -> "Classical"
        EqPreset.CUSTOM -> "Custom"
    }

    override fun outputKindLabel(kind: OutputKind): String = when (kind) {
        OutputKind.SPEAKER -> "Speaker"
        OutputKind.WIRED -> "Wired"
        OutputKind.BLUETOOTH -> "Bluetooth"
        OutputKind.USB -> "USB"
        OutputKind.CAR -> "Car"
        OutputKind.OTHER -> "Other"
    }

    override fun formatDurationSecs(seconds: ULong): String {
        val total = seconds.toLong()
        val hours = total / 3_600
        val minutes = (total % 3_600) / 60
        val secs = total % 60
        return if (hours > 0) {
            "$hours:${minutes.toString().padStart(2, '0')}:${secs.toString().padStart(2, '0')}"
        } else {
            "$minutes:${secs.toString().padStart(2, '0')}"
        }
    }

    override fun formatBytes(bytes: ULong): String {
        val value = bytes.toDouble()
        val kb = 1024.0
        val mb = kb * 1024.0
        val gb = mb * 1024.0
        return when {
            value >= gb -> "%.1f GB".format(value / gb)
            value >= mb -> "%.0f MB".format(value / mb)
            value > 0.0 -> "%.0f kB".format((value / kb).coerceAtLeast(1.0))
            else -> "empty"
        }
    }

    /**
     * Null and all-zero, which is what a *fake* core answers on the Rust side too
     * (`DunlinCore::fake` has no `CoreInfo` and no sink). The adapter must therefore be
     * able to render Diagnostics with neither, and these two lines are what make the tests
     * prove it rather than assume it.
     */
    override fun info(): CoreInfo? = null

    override fun audioSinkStats(): SinkStats = SinkStats(
        opens = 0uL,
        samplesAccepted = 0uL,
        shortWrites = 0uL,
        errors = 0uL,
        lastError = null,
    )

    override fun networkStats(): NetworkStats = NetworkStats(stalls = 0uL, waitedMs = 0uL)

    // ---- equalizer, and a profile per output ----
    //
    // In-memory, with the core's own resolution: `effectiveEqualizer` is the current
    // output's profile or the default, `targetEqualizer` falls back the same way, and
    // `setTargetEqualizer` on an output with no profile is a no-op (`Settings::
    // set_target_equalizer`). Writing that out rather than returning constants is what
    // lets [RustBackendTest] prove the adapter passes each call to the right place.

    var defaultEq: EqualizerSettings = FfiFixtures.flatEqualizer()
    val profiles = linkedMapOf<String, OutputProfile>()
    var liveOutput: OutputInfo? = null

    override fun effectiveEqualizer(): EqualizerSettings = answer(
        "effectiveEqualizer",
        liveOutput?.let { profiles[it.key]?.settings } ?: defaultEq,
    )

    override fun defaultEqualizer(): EqualizerSettings = answer("defaultEqualizer", defaultEq)

    override fun outputProfiles(): List<OutputProfile> =
        answer("outputProfiles", profiles.values.toList())

    override fun targetEqualizer(target: EqEditTarget): EqualizerSettings = answer(
        "targetEqualizer:${target.describe()}",
        when (target) {
            is EqEditTarget.Default -> defaultEq
            is EqEditTarget.Output -> profiles[target.key]?.settings ?: defaultEq
        },
    )

    override suspend fun setTargetEqualizer(target: EqEditTarget, settings: EqualizerSettings) =
        answer("setTargetEqualizer:${target.describe()}", Unit).also {
            when (target) {
                is EqEditTarget.Default -> defaultEq = settings
                is EqEditTarget.Output ->
                    profiles[target.key]?.let { profiles[target.key] = it.copy(settings = settings) }
            }
        }

    override suspend fun createOutputProfile(output: OutputInfo) =
        answer("createOutputProfile:${output.key}", Unit).also {
            profiles.getOrPut(output.key) {
                OutputProfile(output.key, output.label, output.kind, defaultEq)
            }
        }

    override suspend fun removeOutputProfile(key: String) =
        answer("removeOutputProfile:$key", Unit).also { profiles.remove(key) }

    override fun setActiveOutput(output: OutputInfo?) {
        calls += "setActiveOutput:${output?.key}"
        liveOutput = output
    }

    override fun eqPoints(settings: EqualizerSettings): List<EqPoint> =
        answer("eqPoints", settings.customPoints.ifEmpty { listOf(FfiFixtures.flatPoint()) })

    override fun eqResponseCurve(
        settings: EqualizerSettings,
        sampleRate: UInt,
        count: UInt,
    ): List<Double> = answer(
        "eqResponseCurve:$sampleRate:$count",
        List(count.toInt()) { settings.preampDb.toDouble() },
    )

    override fun eqPeakBoostDb(settings: EqualizerSettings): Double =
        answer("eqPeakBoostDb", peakBoost(settings))

    override fun eqAutoPreampDb(settings: EqualizerSettings): Float =
        answer("eqAutoPreampDb", -peakBoost(settings).toFloat())

    private fun peakBoost(settings: EqualizerSettings): Double =
        settings.customPoints.filter { it.enabled }.maxOfOrNull { it.gainDb.toDouble() }
            ?.coerceAtLeast(0.0) ?: 0.0

    /** `EqEditTarget` has no `toString` worth putting in a call log. */
    private fun EqEditTarget.describe(): String = when (this) {
        is EqEditTarget.Default -> "default"
        is EqEditTarget.Output -> key
    }
}
