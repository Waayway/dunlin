package com.vanwaaij.dunlin.backend.rust

import com.vanwaaij.dunlin.backend.Backend
import com.vanwaaij.dunlin.backend.BackendResult
import com.vanwaaij.dunlin.domain.AlbumDetail
import com.vanwaaij.dunlin.domain.AlbumId
import com.vanwaaij.dunlin.domain.ArtistDetail
import com.vanwaaij.dunlin.domain.ArtistId
import com.vanwaaij.dunlin.domain.AudioCacheSettings
import com.vanwaaij.dunlin.domain.AudioCacheUsage
import com.vanwaaij.dunlin.domain.BufferAhead
import com.vanwaaij.dunlin.domain.DeviceLoginTiming
import com.vanwaaij.dunlin.domain.EqEditTarget
import com.vanwaaij.dunlin.domain.EqPoint
import com.vanwaaij.dunlin.domain.EqPreset
import com.vanwaaij.dunlin.domain.EqualizerSettings
import com.vanwaaij.dunlin.domain.HistoryEntry
import com.vanwaaij.dunlin.domain.HomeFeed
import com.vanwaaij.dunlin.domain.Library
import com.vanwaaij.dunlin.domain.LoginStatus
import com.vanwaaij.dunlin.domain.Lyrics
import com.vanwaaij.dunlin.domain.NetworkStats
import com.vanwaaij.dunlin.domain.OutputInfo
import com.vanwaaij.dunlin.domain.OutputProfile
import com.vanwaaij.dunlin.domain.PlaySource
import com.vanwaaij.dunlin.domain.PlayerState
import com.vanwaaij.dunlin.domain.PlaylistDetail
import com.vanwaaij.dunlin.domain.PlaylistId
import com.vanwaaij.dunlin.domain.Quality
import com.vanwaaij.dunlin.domain.RepeatMode
import com.vanwaaij.dunlin.domain.SearchResults
import com.vanwaaij.dunlin.domain.ShuffleMode
import com.vanwaaij.dunlin.domain.SleepTimer
import com.vanwaaij.dunlin.domain.TrackId
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.channels.awaitClose
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.callbackFlow
import kotlinx.coroutines.flow.emitAll
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.stateIn
import uniffi.dunlin_ffi.AudioCacheSettings as FfiAudioCacheSettings
import uniffi.dunlin_ffi.DunlinCoreInterface
import uniffi.dunlin_ffi.PlayerListener
import uniffi.dunlin_ffi.PlayerSnapshot

/**
 * The shared Rust core as the app's [Backend]. A thin adapter and nothing else: every
 * member is one call on [DunlinCoreInterface] plus one mapping function from
 * [CatalogMapping] / [PlayerMapping] / [SessionMapping], wrapped in [RustCalls] so
 * nothing throws into the UI.
 *
 * What it deliberately does *not* do: no caching, no retrying, no filtering, no queue
 * building. The core owns all of that (including the D4 AI filter), which is why the same
 * screens work against [com.vanwaaij.dunlin.backend.fake.FakeBackend] and against TIDAL.
 *
 * **The core arrives late.** `DunlinCore.real` is built on a background thread (see
 * [CoreFactory]) because it opens files, a database and a tokio runtime, and
 * `AppContainer.from(...)` runs on the main thread. So this adapter takes a *provider*
 * rather than a core: every `suspend` member awaits it, and the three synchronous reads
 * answer from [ready], which is set as soon as the first await resolves. A core that
 * failed to build is not hidden — every call answers [BackendResult.Failed] with the
 * message the login screen and Diagnostics both show.
 *
 * Takes [DunlinCoreInterface] rather than the concrete `DunlinCore`, so the JVM tests can
 * drive the whole adapter with a hand-written fake and no native library.
 */
class RustBackend(
    private val provider: suspend () -> DunlinCoreInterface?,
    scope: CoroutineScope,
    /** Why there is no core, when there is none. Shown as the failure of every call. */
    private val unavailable: () -> String = { UNAVAILABLE },
) : Backend {

    /** For the tests and for `rustfake`: a core that is already there. */
    constructor(core: DunlinCoreInterface, scope: CoroutineScope) : this({ core }, scope)

    private val favorites = FavoriteMarks()

    /**
     * The core once it has been seen, for the three members that cannot suspend. Null
     * until the first suspending call resolves — which is `restoreSession()`, the sign-in
     * gate's first act, so by the time any screen reads [loginStatus] it is set.
     */
    @Volatile
    private var ready: DunlinCoreInterface? = null

    /**
     * The last source `play` was asked for. The core's snapshot does not echo it back, and
     * the resume store (phase 9d) needs to know whether the queue came from an album or a
     * playlist. Written before the call, so a failed `play` still names what was tried.
     */
    @Volatile
    private var contextSource: PlaySource? = null

    /**
     * One subscription per backend instance, shared by every collector.
     *
     * `callbackFlow` + `awaitClose { handle.cancel() }` is the shape the FFI was built for:
     * the listener runs on the core's pump thread and must not block, so it only offers
     * the snapshot to the channel. `stateIn(Eagerly)` means a snapshot is already there
     * when a screen collects — `Backend.playerState` promises "always emits once" — and
     * that the pump thread never has a full channel to back up against. Until the core is
     * built, that snapshot is the idle one.
     */
    override val playerState: Flow<PlayerState> = flow {
        val core = awaitCore() ?: return@flow
        emit(RustCalls.readOr(PlayerMapping.idleSnapshot()) { core.playerState() })
        emitAll(subscription(core))
    }
        .map(::state)
        .stateIn(
            scope = scope,
            started = SharingStarted.Eagerly,
            initialValue = state(PlayerMapping.idleSnapshot()),
        )

    // ---- catalogue ----

    override suspend fun home(): BackendResult<HomeFeed> =
        onCore { CatalogMapping.homeFeed(it.home()) }

    override suspend fun search(query: String): BackendResult<SearchResults> =
        onCore { core ->
            val results = CatalogMapping.searchResults(core.search(query))
            results.copy(tracks = favorites.mark(results.tracks))
        }

    override suspend fun album(id: AlbumId): BackendResult<AlbumDetail> =
        onCore { core ->
            val detail = CatalogMapping.albumDetail(core.album(id.value))
            detail.copy(tracks = favorites.mark(detail.tracks))
        }

    override suspend fun artist(id: ArtistId): BackendResult<ArtistDetail> =
        onCore { core ->
            val detail = CatalogMapping.artistDetail(core.artist(id.value))
            detail.copy(topTracks = favorites.mark(detail.topTracks))
        }

    override suspend fun playlist(id: PlaylistId): BackendResult<PlaylistDetail> =
        onCore { core ->
            val detail = CatalogMapping.playlistDetail(core.playlist(id.value))
            detail.copy(tracks = favorites.mark(detail.tracks))
        }

    override suspend fun library(): BackendResult<Library> =
        onCore { core ->
            val library = CatalogMapping.library(core.library())
            favorites.replaceFrom(library.favoriteTracks)
            library.copy(favoriteTracks = favorites.mark(library.favoriteTracks))
        }

    override suspend fun addTracksToPlaylist(
        playlistId: PlaylistId,
        trackIds: List<TrackId>,
    ): BackendResult<Unit> =
        onCore { core -> core.addTracksToPlaylist(playlistId.value, trackIds.map { it.value }) }

    override suspend fun history(): BackendResult<List<HistoryEntry>> =
        onCore { core ->
            core.history().map { entry ->
                val mapped = CatalogMapping.historyEntry(entry)
                mapped.copy(track = favorites.mark(mapped.track))
            }
        }

    override suspend fun lyrics(trackId: TrackId): BackendResult<Lyrics> =
        onCore { CatalogMapping.lyrics(it.lyrics(trackId.value)) }

    override suspend fun setFavorite(trackId: TrackId, favorite: Boolean): BackendResult<Unit> =
        onCore { core ->
            core.setFavorite(trackId.value, favorite)
            favorites.set(trackId.value, favorite)
        }

    // ---- playback ----

    override suspend fun play(source: PlaySource): BackendResult<Unit> =
        onCore { core ->
            contextSource = source
            core.play(PlayerMapping.playSource(source))
        }

    override suspend fun resume(): BackendResult<Unit> = onCore { it.resume() }

    override suspend fun pause(): BackendResult<Unit> = onCore { it.pause() }

    override suspend fun seek(ms: Long): BackendResult<Unit> =
        onCore { it.seek(ms.coerceAtLeast(0).toULong()) }

    override suspend fun next(): BackendResult<Unit> = onCore { it.next() }

    override suspend fun previous(): BackendResult<Unit> = onCore { it.previous() }

    override suspend fun enqueue(trackIds: List<TrackId>): BackendResult<Unit> =
        onCore { core -> core.enqueue(trackIds.map { it.value }) }

    override suspend fun enqueueNext(trackIds: List<TrackId>): BackendResult<Unit> =
        onCore { core -> core.enqueueNext(trackIds.map { it.value }) }

    override suspend fun removeFromQueue(entryId: String): BackendResult<Unit> =
        onCore { it.removeFromQueue(entryId) }

    override suspend fun jumpTo(entryId: String): BackendResult<Unit> =
        onCore { it.jumpTo(entryId) }

    override suspend fun clearUserQueue(): BackendResult<Unit> = onCore { it.clearUserQueue() }

    override suspend fun setShuffle(mode: ShuffleMode): BackendResult<Unit> =
        onCore { it.setShuffle(EnumMapping.shuffle(mode)) }

    override suspend fun setRepeat(mode: RepeatMode): BackendResult<Unit> =
        onCore { it.setRepeat(EnumMapping.repeat(mode)) }

    override suspend fun setVolumePosition(position: Float): BackendResult<Unit> =
        onCore { it.setVolumePosition(position.coerceIn(0f, 1f)) }

    override suspend fun setSleepTimer(timer: SleepTimer): BackendResult<Unit> =
        onCore { it.setSleepTimer(EnumMapping.sleepTimer(timer)) }

    // ---- equalizer (phase 16: a profile per output) ----

    override fun effectiveEqualizer(): EqualizerSettings {
        val core = ready ?: return FLAT_EQUALIZER
        return RustCalls.readOr(FLAT_EQUALIZER) {
            EqualizerMapping.equalizerSettings(core.effectiveEqualizer())
        }
    }

    override fun defaultEqualizer(): EqualizerSettings {
        val core = ready ?: return FLAT_EQUALIZER
        return RustCalls.readOr(FLAT_EQUALIZER) {
            EqualizerMapping.equalizerSettings(core.defaultEqualizer())
        }
    }

    override fun outputProfiles(): List<OutputProfile> {
        val core = ready ?: return emptyList()
        return RustCalls.readOr(emptyList()) {
            core.outputProfiles().map { EqualizerMapping.outputProfile(it) }
        }
    }

    override fun targetEqualizer(target: EqEditTarget): EqualizerSettings {
        val core = ready ?: return FLAT_EQUALIZER
        return RustCalls.readOr(FLAT_EQUALIZER) {
            EqualizerMapping.equalizerSettings(core.targetEqualizer(EqualizerMapping.eqEditTarget(target)))
        }
    }

    override suspend fun setTargetEqualizer(
        target: EqEditTarget,
        settings: EqualizerSettings,
    ): BackendResult<Unit> = onCore {
        it.setTargetEqualizer(
            EqualizerMapping.eqEditTarget(target),
            EqualizerMapping.equalizerSettings(settings),
        )
    }

    override suspend fun createOutputProfile(output: OutputInfo): BackendResult<Unit> =
        onCore { it.createOutputProfile(EqualizerMapping.outputInfo(output)) }

    override suspend fun removeOutputProfile(key: String): BackendResult<Unit> =
        onCore { it.removeOutputProfile(key) }

    override fun setActiveOutput(output: OutputInfo?) {
        val core = ready ?: return
        RustCalls.readOr(Unit) { core.setActiveOutput(output?.let { EqualizerMapping.outputInfo(it) }) }
    }

    override fun eqPoints(settings: EqualizerSettings): List<EqPoint> {
        val core = ready ?: return emptyList()
        return RustCalls.readOr(emptyList()) {
            core.eqPoints(EqualizerMapping.equalizerSettings(settings))
                .map { EqualizerMapping.eqPoint(it) }
        }
    }

    override fun eqResponseCurve(settings: EqualizerSettings, sampleRateHz: Int, count: Int): List<Double> {
        val core = ready ?: return emptyList()
        return RustCalls.readOr(emptyList()) {
            core.eqResponseCurve(
                EqualizerMapping.equalizerSettings(settings),
                sampleRateHz.toUInt(),
                count.toUInt(),
            )
        }
    }

    override fun eqPeakBoostDb(settings: EqualizerSettings): Double {
        val core = ready ?: return 0.0
        return RustCalls.readOr(0.0) { core.eqPeakBoostDb(EqualizerMapping.equalizerSettings(settings)) }
    }

    override fun eqAutoPreampDb(settings: EqualizerSettings): Float {
        val core = ready ?: return 0f
        return RustCalls.readOr(0f) { core.eqAutoPreampDb(EqualizerMapping.equalizerSettings(settings)) }
    }

    // ---- session ----

    override fun loginStatus(): LoginStatus {
        val core = ready ?: return LoginStatus.LoggedOut
        return RustCalls.readOr(LoginStatus.LoggedOut) { SessionMapping.loginStatus(core.loginStatus()) }
    }

    override suspend fun restoreSession(): BackendResult<Unit> = onCore { it.restoreSession() }

    override suspend fun startDeviceLogin(): BackendResult<Unit> = onCore { it.startDeviceLogin() }

    override suspend fun pollDeviceLogin(): BackendResult<Unit> = onCore { it.pollDeviceLogin() }

    /**
     * The protocol defaults, because the core does not expose the server's numbers yet:
     * `tidal-api` stores the device link's `interval` and `expires_in` in its pending
     * login (`crates/tidal-api/src/session.rs`) but `dunlin_core::dto::LoginStatus` carries
     * neither. The defaults are the conservative direction — polling every 5 s is never
     * faster than a server-sent interval, so this cannot get the client rate-limited; a
     * code that TIDAL kept alive for longer than five minutes would be declared expired
     * early, and the retry asks for a new one.
     */
    override fun deviceLoginTiming(): DeviceLoginTiming = DeviceLoginTiming()

    override suspend fun startLogin(): BackendResult<Unit> = onCore { it.startLogin() }

    override suspend fun finishLogin(redirectUrl: String): BackendResult<Unit> =
        onCore { it.finishLogin(redirectUrl) }

    override suspend fun logout(): BackendResult<Unit> = onCore { it.logout() }

    // ---- settings ----

    override suspend fun setAllowAiTracks(allow: Boolean): BackendResult<Unit> =
        onCore { it.setAllowAiTracks(allow) }

    override fun allowAiTracks(): Boolean {
        val core = ready ?: return false
        return RustCalls.readOr(false) { core.allowAiTracks() }
    }

    override suspend fun setBufferAhead(ahead: BufferAhead): BackendResult<Unit> =
        onCore { it.setBufferAhead(EnumMapping.bufferAhead(ahead)) }

    override fun bufferAhead(): BufferAhead {
        val core = ready ?: return BufferAhead.Long
        return RustCalls.readOr(BufferAhead.Long) { EnumMapping.bufferAhead(core.bufferAhead()) }
    }

    override suspend fun setQuality(quality: Quality): BackendResult<Unit> =
        onCore { it.setQuality(EnumMapping.quality(quality)) }

    override fun quality(): Quality {
        val core = ready ?: return Quality.HiRes
        return RustCalls.readOr(Quality.HiRes) { EnumMapping.quality(core.quality()) }
    }

    override suspend fun setAutoplay(enabled: Boolean): BackendResult<Unit> =
        onCore { it.setAutoplay(enabled) }

    override fun autoplay(): Boolean {
        val core = ready ?: return true
        return RustCalls.readOr(true) { core.autoplay() }
    }

    override suspend fun setAudioCache(settings: AudioCacheSettings): BackendResult<Unit> =
        onCore {
            it.setAudioCache(
                FfiAudioCacheSettings(
                    enabled = settings.enabled,
                    limit = EnumMapping.audioCacheLimit(settings.limit),
                ),
            )
        }

    override fun audioCache(): AudioCacheSettings {
        val core = ready ?: return AudioCacheSettings()
        return RustCalls.readOr(AudioCacheSettings()) {
            val settings = core.audioCache()
            AudioCacheSettings(
                enabled = settings.enabled,
                limit = EnumMapping.audioCacheLimit(settings.limit),
            )
        }
    }

    override fun audioCacheUsage(): AudioCacheUsage {
        val core = ready ?: return AudioCacheUsage()
        return RustCalls.readOr(AudioCacheUsage()) {
            val usage = core.audioCacheUsage()
            AudioCacheUsage(
                usageBytes = usage.usageBytes.toLong(),
                entryCount = usage.entryCount.toLong(),
                hits = usage.hits.toLong(),
                misses = usage.misses.toLong(),
            )
        }
    }

    override suspend fun clearAudioCache(): BackendResult<Unit> = onCore { it.clearAudioCache() }

    override suspend fun setCrossfadeSecs(secs: Int): BackendResult<Unit> =
        onCore { it.setCrossfadeSecs(secs.coerceIn(0, 255).toUByte()) }

    override fun crossfadeSecs(): Int {
        val core = ready ?: return 0
        return RustCalls.readOr(0) { core.crossfadeSecs().toInt() }
    }

    override suspend fun setSpeed(speed: Float): BackendResult<Unit> =
        onCore { it.setSpeed(speed) }

    // ---- diagnostics ----

    override fun networkStats(): NetworkStats {
        val core = ready ?: return NetworkStats(0, 0)
        return RustCalls.readOr(NetworkStats(0, 0)) {
            val stats = core.networkStats()
            NetworkStats(stalls = stats.stalls.toLong(), waitedMs = stats.waitedMs.toLong())
        }
    }

    // ---- internals ----

    /**
     * One call on the core, or one honest failure. The two layers are different: a core
     * that is **not there** is a build failure the owner has to see, and a call that
     * **threw** is the core's own typed error, which [RustCalls] turns into the sentence
     * the UI shows.
     */
    private suspend fun <T> onCore(body: suspend (DunlinCoreInterface) -> T): BackendResult<T> {
        val core = awaitCore() ?: return BackendResult.Failed(RustCalls.record(unavailable()))
        return RustCalls.result { body(core) }
    }

    private suspend fun awaitCore(): DunlinCoreInterface? {
        ready?.let { return it }
        val core = try {
            provider()
        } catch (error: Throwable) {
            if (error is kotlin.coroutines.cancellation.CancellationException) throw error
            RustCalls.record(RustCalls.unexpected(error))
            null
        }
        ready = core
        return core
    }

    private fun subscription(core: DunlinCoreInterface): Flow<PlayerSnapshot> = callbackFlow {
        val listener = object : PlayerListener {
            override fun onState(snapshot: PlayerSnapshot) {
                trySend(snapshot)
            }
        }
        val handle = core.subscribe(listener)
        awaitClose { handle.cancel() }
    }

    private fun state(snapshot: PlayerSnapshot): PlayerState {
        val mapped = PlayerMapping.snapshot(snapshot, contextSource)
        return mapped.copy(current = mapped.current?.let(favorites::mark))
    }

    private companion object {
        const val UNAVAILABLE = "The Dunlin core is not running: see Settings > Diagnostics."

        /** The answer before the core has resolved — flat, same as a fresh install. */
        val FLAT_EQUALIZER = EqualizerSettings(EqPreset.Flat, emptyList(), 0f, false)
    }
}
