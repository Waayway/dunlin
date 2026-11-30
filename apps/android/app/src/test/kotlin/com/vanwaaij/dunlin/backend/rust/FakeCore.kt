package com.vanwaaij.dunlin.backend.rust

import uniffi.dunlin_ffi.AlbumDetail
import uniffi.dunlin_ffi.ArtistDetail
import uniffi.dunlin_ffi.CoreInfo
import uniffi.dunlin_ffi.DunlinCoreInterface
import uniffi.dunlin_ffi.DunlinException
import uniffi.dunlin_ffi.HistoryEntry
import uniffi.dunlin_ffi.HomeFeed
import uniffi.dunlin_ffi.LibraryPage
import uniffi.dunlin_ffi.LoginStatus
import uniffi.dunlin_ffi.Lyrics
import uniffi.dunlin_ffi.NoHandle
import uniffi.dunlin_ffi.PlaySource
import uniffi.dunlin_ffi.PlayerListener
import uniffi.dunlin_ffi.PlayerSnapshot
import uniffi.dunlin_ffi.PlaylistDetail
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

    override suspend fun removeFromQueue(entryId: String) = answer("removeFromQueue:$entryId", Unit)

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
}
