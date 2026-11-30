package com.vanwaaij.dunlin.backend.rust

import com.vanwaaij.dunlin.backend.Backend
import com.vanwaaij.dunlin.backend.BackendResult
import com.vanwaaij.dunlin.domain.AlbumDetail
import com.vanwaaij.dunlin.domain.AlbumId
import com.vanwaaij.dunlin.domain.ArtistDetail
import com.vanwaaij.dunlin.domain.ArtistId
import com.vanwaaij.dunlin.domain.DeviceLoginTiming
import com.vanwaaij.dunlin.domain.HistoryEntry
import com.vanwaaij.dunlin.domain.HomeFeed
import com.vanwaaij.dunlin.domain.Library
import com.vanwaaij.dunlin.domain.LoginStatus
import com.vanwaaij.dunlin.domain.Lyrics
import com.vanwaaij.dunlin.domain.PlaySource
import com.vanwaaij.dunlin.domain.PlayerState
import com.vanwaaij.dunlin.domain.PlaylistDetail
import com.vanwaaij.dunlin.domain.PlaylistId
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
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.stateIn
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
 * Takes [DunlinCoreInterface] rather than the concrete `DunlinCore`, so the JVM tests can
 * drive the whole adapter with a hand-written fake and no native library.
 */
class RustBackend(
    private val core: DunlinCoreInterface,
    scope: CoroutineScope,
) : Backend {

    private val favorites = FavoriteMarks()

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
     * the snapshot to the channel. `stateIn(Eagerly)` means the first snapshot is already
     * there when a screen collects — `Backend.playerState` promises "always emits once" —
     * and that the pump thread never has a full channel to back up against.
     */
    override val playerState: Flow<PlayerState> = callbackFlow {
        val listener = object : PlayerListener {
            override fun onState(snapshot: PlayerSnapshot) {
                trySend(snapshot)
            }
        }
        val handle = core.subscribe(listener)
        awaitClose { handle.cancel() }
    }
        .map(::state)
        .stateIn(
            scope = scope,
            started = SharingStarted.Eagerly,
            initialValue = state(
                RustCalls.readOr(PlayerMapping.idleSnapshot()) { core.playerState() },
            ),
        )

    // ---- catalogue ----

    override suspend fun home(): BackendResult<HomeFeed> =
        RustCalls.result { CatalogMapping.homeFeed(core.home()) }

    override suspend fun search(query: String): BackendResult<SearchResults> =
        RustCalls.result {
            val results = CatalogMapping.searchResults(core.search(query))
            results.copy(tracks = favorites.mark(results.tracks))
        }

    override suspend fun album(id: AlbumId): BackendResult<AlbumDetail> =
        RustCalls.result {
            val detail = CatalogMapping.albumDetail(core.album(id.value))
            detail.copy(tracks = favorites.mark(detail.tracks))
        }

    override suspend fun artist(id: ArtistId): BackendResult<ArtistDetail> =
        RustCalls.result {
            val detail = CatalogMapping.artistDetail(core.artist(id.value))
            detail.copy(topTracks = favorites.mark(detail.topTracks))
        }

    override suspend fun playlist(id: PlaylistId): BackendResult<PlaylistDetail> =
        RustCalls.result {
            val detail = CatalogMapping.playlistDetail(core.playlist(id.value))
            detail.copy(tracks = favorites.mark(detail.tracks))
        }

    override suspend fun library(): BackendResult<Library> =
        RustCalls.result {
            val library = CatalogMapping.library(core.library())
            favorites.replaceFrom(library.favoriteTracks)
            library.copy(favoriteTracks = favorites.mark(library.favoriteTracks))
        }

    override suspend fun history(): BackendResult<List<HistoryEntry>> =
        RustCalls.result {
            core.history().map { entry ->
                val mapped = CatalogMapping.historyEntry(entry)
                mapped.copy(track = favorites.mark(mapped.track))
            }
        }

    override suspend fun lyrics(trackId: TrackId): BackendResult<Lyrics> =
        RustCalls.result { CatalogMapping.lyrics(core.lyrics(trackId.value)) }

    override suspend fun setFavorite(trackId: TrackId, favorite: Boolean): BackendResult<Unit> =
        RustCalls.result {
            core.setFavorite(trackId.value, favorite)
            favorites.set(trackId.value, favorite)
        }

    // ---- playback ----

    override suspend fun play(source: PlaySource): BackendResult<Unit> =
        RustCalls.result {
            contextSource = source
            core.play(PlayerMapping.playSource(source))
        }

    override suspend fun resume(): BackendResult<Unit> = RustCalls.result { core.resume() }

    override suspend fun pause(): BackendResult<Unit> = RustCalls.result { core.pause() }

    override suspend fun seek(ms: Long): BackendResult<Unit> =
        RustCalls.result { core.seek(ms.coerceAtLeast(0).toULong()) }

    override suspend fun next(): BackendResult<Unit> = RustCalls.result { core.next() }

    override suspend fun previous(): BackendResult<Unit> = RustCalls.result { core.previous() }

    override suspend fun enqueue(trackIds: List<TrackId>): BackendResult<Unit> =
        RustCalls.result { core.enqueue(trackIds.map { it.value }) }

    override suspend fun removeFromQueue(entryId: String): BackendResult<Unit> =
        RustCalls.result { core.removeFromQueue(entryId) }

    override suspend fun setShuffle(mode: ShuffleMode): BackendResult<Unit> =
        RustCalls.result { core.setShuffle(EnumMapping.shuffle(mode)) }

    override suspend fun setRepeat(mode: RepeatMode): BackendResult<Unit> =
        RustCalls.result { core.setRepeat(EnumMapping.repeat(mode)) }

    override suspend fun setVolumePosition(position: Float): BackendResult<Unit> =
        RustCalls.result { core.setVolumePosition(position.coerceIn(0f, 1f)) }

    override suspend fun setSleepTimer(timer: SleepTimer): BackendResult<Unit> =
        RustCalls.result { core.setSleepTimer(EnumMapping.sleepTimer(timer)) }

    // ---- session ----

    override fun loginStatus(): LoginStatus =
        RustCalls.readOr(LoginStatus.LoggedOut) { SessionMapping.loginStatus(core.loginStatus()) }

    override suspend fun restoreSession(): BackendResult<Unit> =
        RustCalls.result { core.restoreSession() }

    override suspend fun startDeviceLogin(): BackendResult<Unit> =
        RustCalls.result { core.startDeviceLogin() }

    override suspend fun pollDeviceLogin(): BackendResult<Unit> =
        RustCalls.result { core.pollDeviceLogin() }

    /**
     * The protocol defaults, because the core does not expose the server's numbers yet:
     * `tidal-api` stores the device link's `interval` and `expires_in` in its pending
     * login (`crates/tidal-api/src/session.rs`) but `dunlin_core::dto::LoginStatus` carries
     * neither, and this phase changes no Rust. The defaults are the conservative direction
     * — polling every 5 s is never faster than a server-sent interval, so this cannot get
     * the client rate-limited; a code that TIDAL kept alive for longer than five minutes
     * would be declared expired early, and the retry asks for a new one.
     */
    override fun deviceLoginTiming(): DeviceLoginTiming = DeviceLoginTiming()

    override suspend fun startLogin(): BackendResult<Unit> = RustCalls.result { core.startLogin() }

    override suspend fun finishLogin(redirectUrl: String): BackendResult<Unit> =
        RustCalls.result { core.finishLogin(redirectUrl) }

    override suspend fun logout(): BackendResult<Unit> = RustCalls.result { core.logout() }

    // ---- settings ----

    override suspend fun setAllowAiTracks(allow: Boolean): BackendResult<Unit> =
        RustCalls.result { core.setAllowAiTracks(allow) }

    override fun allowAiTracks(): Boolean = RustCalls.readOr(false) { core.allowAiTracks() }

    // ---- internals ----

    private fun state(snapshot: PlayerSnapshot): PlayerState {
        val mapped = PlayerMapping.snapshot(snapshot, contextSource)
        return mapped.copy(current = mapped.current?.let(favorites::mark))
    }
}
