package com.vanwaaij.dunlin.backend.rust

import com.vanwaaij.dunlin.backend.Backend
import com.vanwaaij.dunlin.backend.BackendResult
import com.vanwaaij.dunlin.domain.AlbumDetail
import com.vanwaaij.dunlin.domain.AlbumId
import com.vanwaaij.dunlin.domain.ArtistDetail
import com.vanwaaij.dunlin.domain.ArtistId
import com.vanwaaij.dunlin.domain.HistoryEntry
import com.vanwaaij.dunlin.domain.HomeFeed
import com.vanwaaij.dunlin.domain.Library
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
import kotlinx.coroutines.flow.Flow

/**
 * STUB. Phase 8 fills this in; nothing calls it yet (the DI container only builds it when
 * the app is assembled with `-Pdunlin.backend=rust`).
 *
 * ## What it will wrap
 *
 * `crates/dunlin-ffi` exposes the shared Rust core through UniFFI 0.29+. The generated
 * Kotlin lands in this package as `uniffi.dunlin.*` and gives us, roughly:
 *
 * - `DunlinCore` — an object with `suspend` methods for the catalogue calls. UniFFI maps
 *   Rust `async fn` onto Kotlin `suspend fun` directly, so [Backend]'s signatures already
 *   match and this class is a thin mapping layer, not an adapter with its own logic.
 * - a callback interface `PlayerStateListener` that the core calls on every state change.
 *   [playerState] becomes `callbackFlow { val handle = core.addListener(...); awaitClose { core.removeListener(handle) } }`.
 * - Rust-side errors arrive as a UniFFI error enum. Each one is mapped to
 *   [BackendResult.Failed] with a message here: that is why [Backend] promises never to
 *   throw, and why no screen needs a try/catch.
 * - the domain types in `com.vanwaaij.dunlin.domain` are deliberately plain Kotlin and
 *   independent of UniFFI's generated records, so a change in the FFI surface is absorbed
 *   by a mapper file in this package instead of rippling into every screen.
 *
 * The three things phase 8 must add alongside this class:
 * 1. `implementation(project(":dunlin-ffi"))` or the generated AAR, plus the `jniLibs` for
 *    arm64-v8a, armeabi-v7a and x86_64 built by `cargo ndk`;
 * 2. `System.loadLibrary("dunlin")` on first use (UniFFI's generated code does this);
 * 3. the Keystore callback of phase 8e, handed to the core at construction so the TIDAL
 *    session never lands in a plain file.
 */
class RustBackend : Backend {

    private fun missing(): Nothing = throw NotImplementedError("Phase 8")

    override val playerState: Flow<PlayerState> get() = missing()

    override suspend fun home(): BackendResult<HomeFeed> = missing()

    override suspend fun search(query: String): BackendResult<SearchResults> = missing()

    override suspend fun album(id: AlbumId): BackendResult<AlbumDetail> = missing()

    override suspend fun artist(id: ArtistId): BackendResult<ArtistDetail> = missing()

    override suspend fun playlist(id: PlaylistId): BackendResult<PlaylistDetail> = missing()

    override suspend fun library(): BackendResult<Library> = missing()

    override suspend fun history(): BackendResult<List<HistoryEntry>> = missing()

    override suspend fun lyrics(trackId: TrackId): BackendResult<Lyrics> = missing()

    override suspend fun setFavorite(trackId: TrackId, favorite: Boolean): BackendResult<Unit> = missing()

    override suspend fun play(source: PlaySource): BackendResult<Unit> = missing()

    override suspend fun resume(): BackendResult<Unit> = missing()

    override suspend fun pause(): BackendResult<Unit> = missing()

    override suspend fun seek(ms: Long): BackendResult<Unit> = missing()

    override suspend fun next(): BackendResult<Unit> = missing()

    override suspend fun previous(): BackendResult<Unit> = missing()

    override suspend fun enqueue(trackIds: List<TrackId>): BackendResult<Unit> = missing()

    override suspend fun removeFromQueue(entryId: String): BackendResult<Unit> = missing()

    override suspend fun setShuffle(mode: ShuffleMode): BackendResult<Unit> = missing()

    override suspend fun setRepeat(mode: RepeatMode): BackendResult<Unit> = missing()

    override suspend fun setVolumePosition(position: Float): BackendResult<Unit> = missing()

    override suspend fun setSleepTimer(timer: SleepTimer): BackendResult<Unit> = missing()

    override suspend fun setAllowAiTracks(allow: Boolean): BackendResult<Unit> = missing()
}
