package com.vanwaaij.dunlin.backend.fake

import com.vanwaaij.dunlin.backend.Backend
import com.vanwaaij.dunlin.backend.BackendResult
import com.vanwaaij.dunlin.backend.LoginScenario
import com.vanwaaij.dunlin.domain.AiContext
import com.vanwaaij.dunlin.domain.AiFilter
import com.vanwaaij.dunlin.domain.Album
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
import com.vanwaaij.dunlin.domain.HomeItem
import com.vanwaaij.dunlin.domain.Library
import com.vanwaaij.dunlin.domain.LoginStatus
import com.vanwaaij.dunlin.domain.Lyrics
import com.vanwaaij.dunlin.domain.LyricsLine
import com.vanwaaij.dunlin.domain.NetworkStats
import com.vanwaaij.dunlin.domain.OutputInfo
import com.vanwaaij.dunlin.domain.OutputProfile
import com.vanwaaij.dunlin.domain.PlaySource
import com.vanwaaij.dunlin.domain.PlayerState
import com.vanwaaij.dunlin.domain.Playlist
import com.vanwaaij.dunlin.domain.PlaylistDetail
import com.vanwaaij.dunlin.domain.PlaylistId
import com.vanwaaij.dunlin.domain.Quality
import com.vanwaaij.dunlin.domain.RepeatMode
import com.vanwaaij.dunlin.domain.SearchResults
import com.vanwaaij.dunlin.domain.Shelf
import com.vanwaaij.dunlin.domain.ShuffleMode
import com.vanwaaij.dunlin.domain.SleepTimer
import com.vanwaaij.dunlin.domain.Track
import com.vanwaaij.dunlin.domain.TrackId
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

/**
 * Deterministic in-memory [Backend]. Same [seed], same catalogue and same ordering, every
 * run — tests, previews and the owner's walkthrough all see identical data.
 *
 * The catalogue is [FixtureCatalogue]; the simulated transport is [FakePlayer], driven by
 * [tick]. Nothing here touches the network, a file or a sound card, and no audio is produced.
 *
 * The AI filter (decision D4) is applied in this class, not in the UI: [home] drops
 * AI-tagged tracks from every shelf, [play] and [enqueue] refuse them, and [search] returns
 * them anyway so an exact-title search always finds them.
 */
class FakeBackend(
    seed: Long = DEFAULT_SEED,
    allowAiTracks: Boolean = false,
    /** Which scripted sign-in to play; [LoginScenario.AlreadySignedIn] skips the screen. */
    loginScenario: LoginScenario = LoginScenario.DEFAULT,
    /** Set to make a chosen call fail, so the error state can be exercised by hand. */
    private val failing: Set<Call> = emptySet(),
) : Backend {

    /** The calls [failing] can switch to a [BackendResult.Failed]. */
    enum class Call { Home, Search, Album, Artist, Playlist, Library, History, Lyrics }

    private val catalogue = FixtureCatalogue(seed)
    private val player = FakePlayer(shuffleSeed = seed)
    private val mutex = Mutex()
    private val favorites = mutableMapOf<String, Boolean>()

    /** How many tracks "Add to playlist" has added to each fixture playlist this session. */
    private val playlistAdditions = mutableMapOf<String, Int>()

    private var allowAi: Boolean = allowAiTracks

    /** D17/phase 22a. Nothing here ever touches the network, so it has no effect. */
    private var bufferAheadSetting: BufferAhead = BufferAhead.Long

    /** F-2. Nothing here ever resolves a stream, so there is nothing to apply it to. */
    private var qualitySetting: Quality = Quality.HiRes

    /**
     * Phase 25/D18. This fake never ends a queue on its own, so there is nothing to
     * trigger it, but the setting itself still round-trips for the Settings row.
     */
    private var autoplaySetting: Boolean = true

    /** D17/phase 22b. Nothing here ever writes a file, so there is nothing to cache. */
    private var audioCacheSettings: AudioCacheSettings = AudioCacheSettings()

    /** F-24. Nothing here crossfades, so there is nothing to apply it to. */
    private var crossfadeSecsSetting: Int = 0

    /**
     * A fixed fixture once the setting is on, so the owner's walkthrough and a
     * screenshot see a plausible Storage row and Diagnostics line rather than a cache
     * that always reads empty — this fake does not simulate an actual download. Reset
     * to zero by [clearAudioCache] and by [logout], the same as the real core's cache.
     */
    private var audioCacheUsage: AudioCacheUsage = AudioCacheUsage()

    // ---- equalizer (phase 16) ----
    private var defaultEqualizer = EqualizerSettings(EqPreset.Flat, emptyList(), 0f, false)
    private val outputProfiles = mutableMapOf<String, OutputProfile>()
    private var currentOutput: OutputInfo? = null

    override val playerState: Flow<PlayerState> = player.state

    // ---- catalogue ----

    override suspend fun home(): BackendResult<HomeFeed> = guard(Call.Home) {
        // Every home shelf, not only the recommendations, drops an album the filter has
        // left with no playable track (D4: "removed from home and radio shelves").
        val shown = catalogue.albums.filter { album ->
            AiFilter.visible(catalogue.tracksByAlbum.getValue(album.id.value), allowAi, AiContext.Recommendation)
                .isNotEmpty()
        }
        HomeFeed(
            shelves = listOf(
                Shelf("recent", "Recently played", shown.take(SHELF_SIZE).asHomeItems()),
                Shelf(
                    "for-you",
                    "Made for you",
                    shown.drop(2).take(SHELF_SIZE).asHomeItems(),
                    isRecommendation = true,
                ),
                // A mixed shelf, because a real TIDAL shelf is: it is what exercises the
                // three card shapes in `ShelfCard`.
                Shelf(
                    "radio",
                    "Dunlin radio",
                    shown.reversed().take(SHELF_SIZE - 2).asHomeItems() +
                        catalogue.playlists.map { HomeItem.PlaylistItem(it) } +
                        catalogue.artists.take(2).map { HomeItem.ArtistItem(it) },
                    isRecommendation = true,
                ),
                Shelf(
                    "new",
                    "New releases",
                    shown.sortedByDescending { it.year ?: 0 }.take(SHELF_SIZE).asHomeItems(),
                ),
            ),
        )
    }

    override suspend fun search(query: String): BackendResult<SearchResults> = guard(Call.Search) {
        val needle = query.trim()
        if (needle.isEmpty()) return@guard SearchResults(query = query)
        val lower = needle.lowercase()
        // Exact title first, then substring: an exact-title search must always find an
        // AI-tagged track even when AI tracks are off (D4).
        val tracks = catalogue.allTracks
            .filter { it.title.equals(needle, ignoreCase = true) || it.title.lowercase().contains(lower) }
            .sortedBy { if (it.title.equals(needle, ignoreCase = true)) 0 else 1 }
        SearchResults(
            query = query,
            tracks = AiFilter.visible(tracks, allowAi, AiContext.Search).take(SEARCH_LIMIT),
            albums = catalogue.albums.filter { it.title.lowercase().contains(lower) },
            artists = catalogue.artists.filter { it.name.lowercase().contains(lower) },
            playlists = catalogue.playlists.filter { it.title.lowercase().contains(lower) },
        )
    }

    override suspend fun album(id: AlbumId): BackendResult<AlbumDetail> = guard(Call.Album) {
        val album = catalogue.albums.firstOrNull { it.id == id }
            ?: return BackendResult.Failed("No album with id ${id.value}")
        AlbumDetail(
            album = album,
            // The album page keeps AI tracks visible but blocked, like the desktop: the
            // user asked for this album by name, so hiding rows would look like data loss.
            tracks = catalogue.tracksByAlbum.getValue(id.value).map { it.withFavoriteOverride() },
        )
    }

    override suspend fun artist(id: ArtistId): BackendResult<ArtistDetail> = guard(Call.Artist) {
        val artist = catalogue.artists.firstOrNull { it.id == id }
            ?: return BackendResult.Failed("No artist with id ${id.value}")
        ArtistDetail(
            artist = artist,
            topTracks = AiFilter.visible(catalogue.topTracksOf(id), allowAi, AiContext.Recommendation)
                .map { it.withFavoriteOverride() },
            albums = catalogue.albumsOf(id),
        )
    }

    override suspend fun playlist(id: PlaylistId): BackendResult<PlaylistDetail> = guard(Call.Playlist) {
        val index = catalogue.playlists.indexOfFirst { it.id == id }
        if (index < 0) return BackendResult.Failed("No playlist with id ${id.value}")
        PlaylistDetail(
            playlist = catalogue.playlists[index].withPlaylistAdditions(),
            tracks = catalogue.playlistTracks(index).map { it.withFavoriteOverride() },
        )
    }

    override suspend fun library(): BackendResult<Library> = guard(Call.Library) {
        Library(
            favoriteTracks = catalogue.allTracks.map { it.withFavoriteOverride() }.filter { it.isFavorite },
            albums = catalogue.albums.take(LIBRARY_ALBUMS),
            artists = catalogue.artists,
            playlists = catalogue.playlists.map { it.withPlaylistAdditions() },
        )
    }

    /** The track menu's "Add to playlist": grows the fixture playlist's own track count. */
    override suspend fun addTracksToPlaylist(
        playlistId: PlaylistId,
        trackIds: List<TrackId>,
    ): BackendResult<Unit> = mutex.withLock {
        if (catalogue.playlists.none { it.id == playlistId }) {
            return BackendResult.Failed("No playlist with id ${playlistId.value}")
        }
        playlistAdditions[playlistId.value] = (playlistAdditions[playlistId.value] ?: 0) + trackIds.size
        BackendResult.Ok(Unit)
    }

    override suspend fun history(): BackendResult<List<HistoryEntry>> = guard(Call.History) {
        catalogue.history().map { it.copy(track = it.track.withFavoriteOverride()) }
    }

    override suspend fun lyrics(trackId: TrackId): BackendResult<Lyrics> = guard(Call.Lyrics) {
        val track = catalogue.allTracks.firstOrNull { it.id == trackId }
            ?: return BackendResult.Failed("No track with id ${trackId.value}")
        if (track.trackNumber % NO_LYRICS_EVERY == 0) {
            return BackendResult.Failed("No lyrics for this track")
        }
        val step = (track.durationMs / (LYRIC_LINES.size + 1)).coerceAtLeast(1_000)
        Lyrics(
            trackId = trackId,
            lines = LYRIC_LINES.mapIndexed { index, text -> LyricsLine(atMs = step * (index + 1), text = text) },
            isSynced = true,
        )
    }

    override suspend fun setFavorite(trackId: TrackId, favorite: Boolean): BackendResult<Unit> =
        mutex.withLock {
            favorites[trackId.value] = favorite
            player.updateCurrent { track ->
                if (track.id == trackId) track.copy(isFavorite = favorite) else track
            }
            BackendResult.Ok(Unit)
        }

    // ---- playback ----

    override suspend fun play(source: PlaySource): BackendResult<Unit> = mutex.withLock {
        val resolved = catalogue.resolve(source) ?: return BackendResult.Failed("Nothing to play")
        val playable = AiFilter.playable(resolved.tracks, allowAi).map { it.withFavoriteOverride() }
        if (playable.isEmpty()) return BackendResult.Failed(AiFilter.BLOCKED_MESSAGE)
        player.load(
            tracks = playable,
            contextLabel = resolved.label,
            startAt = playable.firstOrNull { it.id == resolved.startAt },
            source = source,
        )
        BackendResult.Ok(Unit)
    }

    override suspend fun resume(): BackendResult<Unit> = mutex.withLock {
        if (player.resume()) BackendResult.Ok(Unit) else BackendResult.Failed("Nothing is loaded")
    }

    override suspend fun pause(): BackendResult<Unit> = mutex.withLock {
        player.pause()
        BackendResult.Ok(Unit)
    }

    override suspend fun seek(ms: Long): BackendResult<Unit> = mutex.withLock {
        player.seek(ms)
        BackendResult.Ok(Unit)
    }

    override suspend fun next(): BackendResult<Unit> = mutex.withLock {
        player.next()
        BackendResult.Ok(Unit)
    }

    override suspend fun previous(): BackendResult<Unit> = mutex.withLock {
        player.previous()
        BackendResult.Ok(Unit)
    }

    override suspend fun enqueue(trackIds: List<TrackId>): BackendResult<Unit> = mutex.withLock {
        val tracks = trackIds.mapNotNull { id -> catalogue.allTracks.firstOrNull { it.id == id } }
        val playable = AiFilter.playable(tracks, allowAi).map { it.withFavoriteOverride() }
        if (playable.isEmpty()) return BackendResult.Failed(AiFilter.BLOCKED_MESSAGE)
        player.enqueue(playable)
        BackendResult.Ok(Unit)
    }

    override suspend fun enqueueNext(trackIds: List<TrackId>): BackendResult<Unit> = mutex.withLock {
        val tracks = trackIds.mapNotNull { id -> catalogue.allTracks.firstOrNull { it.id == id } }
        val playable = AiFilter.playable(tracks, allowAi).map { it.withFavoriteOverride() }
        if (playable.isEmpty()) return BackendResult.Failed(AiFilter.BLOCKED_MESSAGE)
        player.enqueueNext(playable)
        BackendResult.Ok(Unit)
    }

    override suspend fun removeFromQueue(entryId: String): BackendResult<Unit> = mutex.withLock {
        player.removeEntry(entryId)
        BackendResult.Ok(Unit)
    }

    override suspend fun jumpTo(entryId: String): BackendResult<Unit> = mutex.withLock {
        player.jumpToEntry(entryId)
        BackendResult.Ok(Unit)
    }

    override suspend fun clearUserQueue(): BackendResult<Unit> = mutex.withLock {
        player.clearUserQueue()
        BackendResult.Ok(Unit)
    }

    override suspend fun setShuffle(mode: ShuffleMode): BackendResult<Unit> = mutex.withLock {
        player.setShuffle(mode)
        BackendResult.Ok(Unit)
    }

    override suspend fun setRepeat(mode: RepeatMode): BackendResult<Unit> = mutex.withLock {
        player.setRepeat(mode)
        BackendResult.Ok(Unit)
    }

    override suspend fun setVolumePosition(position: Float): BackendResult<Unit> = mutex.withLock {
        player.setVolumePosition(position)
        BackendResult.Ok(Unit)
    }

    override suspend fun setSleepTimer(timer: SleepTimer): BackendResult<Unit> = mutex.withLock {
        player.setSleepTimer(timer)
        BackendResult.Ok(Unit)
    }

    // ---- equalizer (phase 16: a profile per output) ----

    override fun effectiveEqualizer(): EqualizerSettings =
        currentOutput?.let { outputProfiles[it.key]?.settings } ?: defaultEqualizer

    override fun defaultEqualizer(): EqualizerSettings = defaultEqualizer

    override fun outputProfiles(): List<OutputProfile> = outputProfiles.values.toList()

    override fun targetEqualizer(target: EqEditTarget): EqualizerSettings = when (target) {
        EqEditTarget.Default -> defaultEqualizer
        is EqEditTarget.Output -> outputProfiles[target.key]?.settings ?: defaultEqualizer
    }

    override suspend fun setTargetEqualizer(
        target: EqEditTarget,
        settings: EqualizerSettings,
    ): BackendResult<Unit> = mutex.withLock {
        when (target) {
            EqEditTarget.Default -> defaultEqualizer = settings
            is EqEditTarget.Output -> outputProfiles[target.key]?.let {
                outputProfiles[target.key] = it.copy(settings = settings)
            }
        }
        BackendResult.Ok(Unit)
    }

    override suspend fun createOutputProfile(output: OutputInfo): BackendResult<Unit> = mutex.withLock {
        outputProfiles.getOrPut(output.key) {
            OutputProfile(output.key, output.label, output.kind, defaultEqualizer)
        }
        BackendResult.Ok(Unit)
    }

    override suspend fun removeOutputProfile(key: String): BackendResult<Unit> = mutex.withLock {
        outputProfiles.remove(key)
        BackendResult.Ok(Unit)
    }

    override fun setActiveOutput(output: OutputInfo?) {
        currentOutput = output
    }

    override fun eqPoints(settings: EqualizerSettings): List<EqPoint> = FakeEqualizer.points(settings)

    /**
     * A shape, not the DSP: see [FakeEqualizer]. `sampleRateHz` is ignored — the fake has
     * no Nyquist to fold a band against, because it designs no filters.
     */
    override fun eqResponseCurve(settings: EqualizerSettings, sampleRateHz: Int, count: Int): List<Double> =
        FakeEqualizer.responseCurve(settings, count)

    override fun eqPeakBoostDb(settings: EqualizerSettings): Double = FakeEqualizer.peakBoostDb(settings)

    override fun eqAutoPreampDb(settings: EqualizerSettings): Float = FakeEqualizer.autoPreampDb(settings)

    /**
     * Settings > Developer > Pretend output (phase 18). The fake has no `AudioManager`
     * route to follow, so this is how the per-output EQ can be walked through without a
     * car: picking an output here is the same call `ActiveOutputs` makes on the real thing.
     */
    fun applyFakeOutput(output: OutputInfo?) {
        setActiveOutput(output)
    }

    override suspend fun setAllowAiTracks(allow: Boolean): BackendResult<Unit> = mutex.withLock {
        allowAi = allow
        // Turning the filter on must also clear what is already queued, otherwise an AI
        // track keeps playing after the switch (D4).
        if (!allow) player.dropTracks { it.isAiGenerated }
        BackendResult.Ok(Unit)
    }

    override fun allowAiTracks(): Boolean = allowAi

    override suspend fun setBufferAhead(ahead: BufferAhead): BackendResult<Unit> = mutex.withLock {
        bufferAheadSetting = ahead
        BackendResult.Ok(Unit)
    }

    override fun bufferAhead(): BufferAhead = bufferAheadSetting

    override suspend fun setQuality(quality: Quality): BackendResult<Unit> = mutex.withLock {
        qualitySetting = quality
        BackendResult.Ok(Unit)
    }

    override fun quality(): Quality = qualitySetting

    override suspend fun setAutoplay(enabled: Boolean): BackendResult<Unit> = mutex.withLock {
        autoplaySetting = enabled
        BackendResult.Ok(Unit)
    }

    override fun autoplay(): Boolean = autoplaySetting

    override suspend fun setAudioCache(settings: AudioCacheSettings): BackendResult<Unit> = mutex.withLock {
        audioCacheSettings = settings
        audioCacheUsage = if (settings.enabled) FIXTURE_USAGE else AudioCacheUsage()
        BackendResult.Ok(Unit)
    }

    override fun audioCache(): AudioCacheSettings = audioCacheSettings

    override fun audioCacheUsage(): AudioCacheUsage = audioCacheUsage

    override suspend fun clearAudioCache(): BackendResult<Unit> = mutex.withLock {
        audioCacheUsage = AudioCacheUsage()
        BackendResult.Ok(Unit)
    }

    override suspend fun setCrossfadeSecs(secs: Int): BackendResult<Unit> = mutex.withLock {
        crossfadeSecsSetting = secs.coerceIn(0, 12)
        BackendResult.Ok(Unit)
    }

    override fun crossfadeSecs(): Int = crossfadeSecsSetting

    override suspend fun setSpeed(speed: Float): BackendResult<Unit> = mutex.withLock {
        player.setSpeed(speed)
        BackendResult.Ok(Unit)
    }

    // ---- diagnostics ----

    /** Nothing here ever touches the network, so there is nothing to have waited for. */
    override fun networkStats(): NetworkStats = NetworkStats(stalls = 0, waitedMs = 0)

    // ---- session ----
    //
    // Signed in by default: the fake has no tokens and nothing to sign in to, and the owner
    // must be able to walk the whole app with `-Pdunlin.backend=fake`. Settings > Developer
    // can switch it to one of the scripted [LoginScenario]s instead, which is the only way
    // to look at the login screen's states without a TIDAL account. See [FakeLogin].

    private val login = FakeLogin(loginScenario)

    override fun loginStatus(): LoginStatus = login.status

    override suspend fun restoreSession(): BackendResult<Unit> = mutex.withLock { login.restoreSession() }

    override suspend fun startDeviceLogin(): BackendResult<Unit> = mutex.withLock { login.startDeviceLogin() }

    override suspend fun pollDeviceLogin(): BackendResult<Unit> = mutex.withLock { login.pollDeviceLogin() }

    override fun deviceLoginTiming(): DeviceLoginTiming = login.timing()

    override suspend fun startLogin(): BackendResult<Unit> = mutex.withLock { login.startLogin() }

    override suspend fun finishLogin(redirectUrl: String): BackendResult<Unit> =
        mutex.withLock { login.finishLogin(redirectUrl) }

    override suspend fun logout(): BackendResult<Unit> = mutex.withLock {
        // Privacy/hygiene (D17/phase 22b): nothing cached here is tied to an account on
        // disk, but signing out is still the moment nothing kept for one user should
        // outlive it — the same reasoning `dunlin_core::Core::logout` has.
        audioCacheUsage = AudioCacheUsage()
        // D26: nothing should keep playing, or keep showing as "now playing", for an
        // account that is no longer signed in.
        player.stop()
        login.logout()
    }

    /**
     * Settings > Developer picked another scripted sign-in. Applied immediately rather than
     * on the next start, because the point of the switch is to *see* the screen: the
     * session resets, the login route takes over and the script runs from its first state.
     */
    suspend fun applyLoginScenario(scenario: LoginScenario) = mutex.withLock { login.apply(scenario) }

    // ---- the simulated clock ----

    /**
     * Advances the simulated playback by [deltaMs]. Called by a coroutine in the DI
     * container while the app is in the foreground, and directly from tests.
     */
    suspend fun tick(deltaMs: Long) {
        mutex.withLock { player.tick(deltaMs) }
    }

    /** What the sleep-timer countdown shows; null when nothing is armed. */
    fun sleepTimerDisplay(): String? = player.sleepTimerDisplay()

    // ---- internals ----

    private fun Track.withFavoriteOverride(): Track =
        favorites[id.value]?.let { copy(isFavorite = it) } ?: this

    private fun Playlist.withPlaylistAdditions(): Playlist =
        playlistAdditions[id.value]?.let { copy(trackCount = trackCount + it) } ?: this

    private fun List<Album>.asHomeItems(): List<HomeItem> =
        map { HomeItem.AlbumItem(it) }

    private inline fun <T> guard(call: Call, body: () -> T): BackendResult<T> =
        if (call in failing) BackendResult.Failed(failureMessage(call)) else BackendResult.Ok(body())

    private fun failureMessage(call: Call) =
        "Could not load ${call.name.lowercase()}: the fake backend is set to fail"

    companion object {
        /** The seed the app and every test use unless they say otherwise. */
        const val DEFAULT_SEED: Long = 20_261_130L

        private const val SHELF_SIZE = 6
        private const val SEARCH_LIMIT = 25
        private const val LIBRARY_ALBUMS = 8
        private const val NO_LYRICS_EVERY = 4

        /** "1.2 GB, 87 tracks, 41 hits / 12 misses" — the brief's own Diagnostics example. */
        private val FIXTURE_USAGE = AudioCacheUsage(
            usageBytes = 1_288_490_189L,
            entryCount = 87L,
            hits = 41L,
            misses = 12L,
        )

        private val LYRIC_LINES = listOf(
            "The tide goes out past the breakwater",
            "and leaves the harbour counting stones",
            "I waited where the ferry turns",
            "for lights that never came",
            "Low water, low water",
            "nothing moves but the cold",
            "and the long shore drift",
        )
    }
}
