package com.vanwaaij.dunlin.backend.fake

import com.vanwaaij.dunlin.backend.Backend
import com.vanwaaij.dunlin.backend.BackendResult
import com.vanwaaij.dunlin.domain.AiContext
import com.vanwaaij.dunlin.domain.AiFilter
import com.vanwaaij.dunlin.domain.AlbumDetail
import com.vanwaaij.dunlin.domain.AlbumId
import com.vanwaaij.dunlin.domain.ArtistDetail
import com.vanwaaij.dunlin.domain.ArtistId
import com.vanwaaij.dunlin.domain.HistoryEntry
import com.vanwaaij.dunlin.domain.HomeFeed
import com.vanwaaij.dunlin.domain.Library
import com.vanwaaij.dunlin.domain.Lyrics
import com.vanwaaij.dunlin.domain.LyricsLine
import com.vanwaaij.dunlin.domain.PlaySource
import com.vanwaaij.dunlin.domain.PlaybackStatus
import com.vanwaaij.dunlin.domain.PlayerState
import com.vanwaaij.dunlin.domain.PlaylistDetail
import com.vanwaaij.dunlin.domain.PlaylistId
import com.vanwaaij.dunlin.domain.QueueItem
import com.vanwaaij.dunlin.domain.RepeatMode
import com.vanwaaij.dunlin.domain.SearchResults
import com.vanwaaij.dunlin.domain.Shelf
import com.vanwaaij.dunlin.domain.ShuffleMode
import com.vanwaaij.dunlin.domain.ShuffleOrder
import com.vanwaaij.dunlin.domain.SleepTimer
import com.vanwaaij.dunlin.domain.SleepTimerCountdown
import com.vanwaaij.dunlin.domain.Track
import com.vanwaaij.dunlin.domain.TrackId
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

/**
 * Deterministic in-memory [Backend]. Same [seed], same catalogue and same ordering, every
 * run — screenshots, tests and the owner's walkthrough all see identical data.
 *
 * Playback is simulated: [tick] advances the position and moves to the next track, so the
 * UI exercises its real code paths without an audio engine. Nothing here touches the
 * network, a file or a sound card.
 *
 * The AI filter (decision D4) is applied in this class, not in the UI: [home] drops
 * AI-tagged tracks from recommendation shelves, [play] refuses them, and [search] returns
 * them anyway so an exact-title search always finds them.
 */
class FakeBackend(
    seed: Long = DEFAULT_SEED,
    allowAiTracks: Boolean = false,
    /** Set to make a chosen call fail, so the error state can be exercised by hand. */
    private val failing: Set<Call> = emptySet(),
) : Backend {

    /** The calls [failing] can switch to a [BackendResult.Failed]. */
    enum class Call { Home, Search, Album, Artist, Playlist, Library, History, Lyrics }

    private val catalogue = FixtureCatalogue(seed)
    private val seedForShuffle = seed
    private val mutex = Mutex()
    private val state = MutableStateFlow(PlayerState(volumePosition = 0.7f))

    private var allowAi: Boolean = allowAiTracks
    private var sleepArmedAtMs: Long = 0
    private var elapsedMs: Long = 0

    override val playerState: Flow<PlayerState> = state.asStateFlow()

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
                Shelf("recent", "Recently played", shown.take(6)),
                Shelf("for-you", "Made for you", shown.drop(2).take(6), isRecommendation = true),
                Shelf("radio", "Dunlin radio", shown.reversed().take(6), isRecommendation = true),
                Shelf("new", "New releases", shown.sortedByDescending { it.year }.take(6)),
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
            tracks = AiFilter.visible(tracks, allowAi, AiContext.Search).take(25),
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
            tracks = catalogue.tracksByAlbum.getValue(id.value),
        )
    }

    override suspend fun artist(id: ArtistId): BackendResult<ArtistDetail> = guard(Call.Artist) {
        val artist = catalogue.artists.firstOrNull { it.id == id }
            ?: return BackendResult.Failed("No artist with id ${id.value}")
        ArtistDetail(
            artist = artist,
            topTracks = AiFilter.visible(catalogue.topTracksOf(id), allowAi, AiContext.Recommendation),
            albums = catalogue.albumsOf(id),
        )
    }

    override suspend fun playlist(id: PlaylistId): BackendResult<PlaylistDetail> = guard(Call.Playlist) {
        val index = catalogue.playlists.indexOfFirst { it.id == id }
        if (index < 0) return BackendResult.Failed("No playlist with id ${id.value}")
        PlaylistDetail(
            playlist = catalogue.playlists[index],
            tracks = catalogue.playlistTracks(index),
        )
    }

    override suspend fun library(): BackendResult<Library> = guard(Call.Library) {
        Library(
            favoriteTracks = catalogue.allTracks.filter { it.isFavorite },
            albums = catalogue.albums.take(8),
            artists = catalogue.artists,
            playlists = catalogue.playlists,
        )
    }

    override suspend fun history(): BackendResult<List<HistoryEntry>> = guard(Call.History) {
        catalogue.history()
    }

    override suspend fun lyrics(trackId: TrackId): BackendResult<Lyrics> = guard(Call.Lyrics) {
        val track = trackById(trackId) ?: return BackendResult.Failed("No track with id ${trackId.value}")
        if (track.trackNumber % 4 == 0) {
            return BackendResult.Failed("No lyrics for this track")
        }
        val step = (track.durationMs / (LYRIC_LINES.size + 1)).coerceAtLeast(1_000)
        Lyrics(
            trackId = trackId,
            lines = LYRIC_LINES.mapIndexed { index, text -> LyricsLine(atMs = step * (index + 1), text = text) },
            isSynced = true,
        )
    }

    override suspend fun setFavorite(trackId: TrackId, favorite: Boolean): BackendResult<Unit> = mutex.withLock {
        favorites[trackId.value] = favorite
        state.value = state.value.let { current ->
            if (current.current?.id == trackId) current.copy(current = current.current.copy(isFavorite = favorite))
            else current
        }
        BackendResult.Ok(Unit)
    }

    // ---- playback ----

    override suspend fun play(source: PlaySource): BackendResult<Unit> = mutex.withLock {
        val (tracks, label) = resolve(source) ?: return BackendResult.Failed("Nothing to play")
        val playable = AiFilter.playable(tracks, allowAi)
        if (playable.isEmpty()) {
            return BackendResult.Failed(AiFilter.BLOCKED_MESSAGE)
        }
        val startAt = startTrackOf(source)
        val ordered = ShuffleOrder.shuffleTracks(playable, state.value.shuffle, seedForShuffle)
        val from = ordered.indexOfFirst { it.id == startAt }.takeIf { it >= 0 } ?: 0
        val queue = ordered.drop(from) + ordered.take(from)
        elapsedMs = 0
        sleepArmedAtMs = 0
        state.value = state.value.copy(
            status = PlaybackStatus.Playing,
            current = queue.first().withFavoriteOverride(),
            positionMs = 0,
            contextLabel = label,
            contextQueue = queue.drop(1).toQueueItems("ctx"),
        )
        BackendResult.Ok(Unit)
    }

    override suspend fun resume(): BackendResult<Unit> = mutex.withLock {
        if (state.value.current == null) return BackendResult.Failed("Nothing is loaded")
        state.value = state.value.copy(status = PlaybackStatus.Playing)
        BackendResult.Ok(Unit)
    }

    override suspend fun pause(): BackendResult<Unit> = mutex.withLock {
        state.value = state.value.copy(status = PlaybackStatus.Paused)
        BackendResult.Ok(Unit)
    }

    override suspend fun seek(ms: Long): BackendResult<Unit> = mutex.withLock {
        val duration = state.value.durationMs
        state.value = state.value.copy(positionMs = ms.coerceIn(0, duration))
        BackendResult.Ok(Unit)
    }

    override suspend fun next(): BackendResult<Unit> = mutex.withLock { advance() }

    override suspend fun previous(): BackendResult<Unit> = mutex.withLock {
        // Same rule as the desktop: restart the track unless we are near its start.
        if (state.value.positionMs > RESTART_WINDOW_MS) {
            state.value = state.value.copy(positionMs = 0)
            return BackendResult.Ok(Unit)
        }
        val previous = played.removeLastOrNull() ?: run {
            state.value = state.value.copy(positionMs = 0)
            return BackendResult.Ok(Unit)
        }
        val current = state.value.current
        state.value = state.value.copy(
            current = previous,
            positionMs = 0,
            contextQueue = (listOfNotNull(current).toQueueItems("ctx") + state.value.contextQueue),
        )
        BackendResult.Ok(Unit)
    }

    override suspend fun enqueue(trackIds: List<TrackId>): BackendResult<Unit> = mutex.withLock {
        val tracks = trackIds.mapNotNull { trackById(it) }
        val playable = AiFilter.playable(tracks, allowAi)
        if (playable.isEmpty()) return BackendResult.Failed(AiFilter.BLOCKED_MESSAGE)
        state.value = state.value.copy(
            userQueue = state.value.userQueue + playable.toQueueItems("user"),
        )
        BackendResult.Ok(Unit)
    }

    override suspend fun removeFromQueue(entryId: String): BackendResult<Unit> = mutex.withLock {
        state.value = state.value.copy(
            userQueue = state.value.userQueue.filterNot { it.entryId == entryId },
            contextQueue = state.value.contextQueue.filterNot { it.entryId == entryId },
        )
        BackendResult.Ok(Unit)
    }

    override suspend fun setShuffle(mode: ShuffleMode): BackendResult<Unit> = mutex.withLock {
        val reordered = if (mode == ShuffleMode.Off) {
            state.value.contextQueue
        } else {
            ShuffleOrder.shuffleTracks(state.value.contextQueue.map { it.track }, mode, seedForShuffle)
                .toQueueItems("ctx")
        }
        state.value = state.value.copy(shuffle = mode, contextQueue = reordered)
        BackendResult.Ok(Unit)
    }

    override suspend fun setRepeat(mode: RepeatMode): BackendResult<Unit> = mutex.withLock {
        state.value = state.value.copy(repeat = mode)
        BackendResult.Ok(Unit)
    }

    override suspend fun setVolumePosition(position: Float): BackendResult<Unit> = mutex.withLock {
        state.value = state.value.copy(volumePosition = position.coerceIn(0f, 1f))
        BackendResult.Ok(Unit)
    }

    override suspend fun setSleepTimer(timer: SleepTimer): BackendResult<Unit> = mutex.withLock {
        sleepArmedAtMs = elapsedMs
        state.value = state.value.copy(sleepTimer = timer)
        BackendResult.Ok(Unit)
    }

    override suspend fun setAllowAiTracks(allow: Boolean): BackendResult<Unit> = mutex.withLock {
        allowAi = allow
        if (!allow) {
            // Turning the filter off must also clear what is already queued, otherwise an
            // AI track keeps playing after the switch (D4).
            state.value = state.value.copy(
                userQueue = state.value.userQueue.filterNot { it.track.isAiGenerated },
                contextQueue = state.value.contextQueue.filterNot { it.track.isAiGenerated },
            )
        }
        BackendResult.Ok(Unit)
    }

    // ---- the simulated clock ----

    /**
     * Advances the simulated playback by [deltaMs]. Called by a coroutine in the DI
     * container while the app is in the foreground, and directly from tests.
     */
    suspend fun tick(deltaMs: Long) {
        mutex.withLock {
            val current = state.value
            if (current.status != PlaybackStatus.Playing || current.current == null) return
            elapsedMs += deltaMs
            val position = current.positionMs + deltaMs
            val ended = position >= current.durationMs
            if (SleepTimerCountdown.shouldStop(current.sleepTimer, elapsedMs - sleepArmedAtMs, ended)) {
                state.value = current.copy(
                    status = PlaybackStatus.Paused,
                    positionMs = if (ended) current.durationMs else position,
                    sleepTimer = SleepTimer.Off,
                )
                return
            }
            if (!ended) {
                state.value = current.copy(positionMs = position)
                return
            }
            advance()
        }
    }

    /** What the sleep-timer countdown shows; null when nothing is armed. */
    fun sleepTimerDisplay(): String? =
        SleepTimerCountdown.display(state.value.sleepTimer, elapsedMs - sleepArmedAtMs)

    // ---- internals ----

    private val favorites = mutableMapOf<String, Boolean>()
    private val played = mutableListOf<Track>()
    private var entryCounter = 0

    private fun advance(): BackendResult<Unit> {
        val current = state.value
        if (current.repeat == RepeatMode.One && current.current != null) {
            state.value = current.copy(positionMs = 0, status = PlaybackStatus.Playing)
            return BackendResult.Ok(Unit)
        }
        current.current?.let { played += it }
        val fromUser = current.userQueue.firstOrNull()
        val next = fromUser ?: current.contextQueue.firstOrNull()
        if (next == null) {
            if (current.repeat == RepeatMode.All && played.isNotEmpty()) {
                val again = played.toList()
                played.clear()
                state.value = current.copy(
                    status = PlaybackStatus.Playing,
                    current = again.first(),
                    positionMs = 0,
                    contextQueue = again.drop(1).toQueueItems("ctx"),
                )
                return BackendResult.Ok(Unit)
            }
            state.value = current.copy(status = PlaybackStatus.Idle, positionMs = 0, current = null)
            return BackendResult.Ok(Unit)
        }
        state.value = current.copy(
            status = PlaybackStatus.Playing,
            current = next.track.withFavoriteOverride(),
            positionMs = 0,
            userQueue = if (fromUser != null) current.userQueue.drop(1) else current.userQueue,
            contextQueue = if (fromUser != null) current.contextQueue else current.contextQueue.drop(1),
        )
        return BackendResult.Ok(Unit)
    }

    private fun resolve(source: PlaySource): Pair<List<Track>, String>? = when (source) {
        is PlaySource.SingleTrack -> trackById(source.id)?.let { listOf(it) to it.albumTitle }
        is PlaySource.Album -> catalogue.tracksByAlbum[source.id.value]?.let { tracks ->
            tracks to (catalogue.albums.firstOrNull { it.id == source.id }?.title ?: "Album")
        }

        is PlaySource.Playlist -> catalogue.playlists.indexOfFirst { it.id == source.id }
            .takeIf { it >= 0 }
            ?.let { catalogue.playlistTracks(it) to catalogue.playlists[it].title }

        is PlaySource.ArtistTopTracks -> catalogue.topTracksOf(source.id).takeIf { it.isNotEmpty() }
            ?.let { it to (catalogue.artists.firstOrNull { a -> a.id == source.id }?.name ?: "Artist") }

        is PlaySource.Tracks -> source.tracks.mapNotNull { trackById(it) }
            .takeIf { it.isNotEmpty() }
            ?.let { it to source.label }
    }

    private fun startTrackOf(source: PlaySource): TrackId? = when (source) {
        is PlaySource.SingleTrack -> source.id
        is PlaySource.Album -> source.startAt
        is PlaySource.Playlist -> source.startAt
        is PlaySource.ArtistTopTracks -> source.startAt
        is PlaySource.Tracks -> source.startAt
    }

    private fun trackById(id: TrackId): Track? =
        catalogue.allTracks.firstOrNull { it.id == id }?.withFavoriteOverride()

    private fun Track.withFavoriteOverride(): Track =
        favorites[id.value]?.let { copy(isFavorite = it) } ?: this

    private fun List<Track>.toQueueItems(prefix: String): List<QueueItem> = map { track ->
        entryCounter += 1
        QueueItem(entryId = "$prefix-$entryCounter", track = track)
    }

    private inline fun <T> guard(call: Call, body: () -> T): BackendResult<T> =
        if (call in failing) BackendResult.Failed(failureMessage(call)) else BackendResult.Ok(body())

    private fun failureMessage(call: Call) = "Could not load ${call.name.lowercase()}: the fake backend is set to fail"

    companion object {
        /** The seed the app and every test use unless they say otherwise. */
        const val DEFAULT_SEED: Long = 20_261_130L

        const val RESTART_WINDOW_MS: Long = 3_000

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
