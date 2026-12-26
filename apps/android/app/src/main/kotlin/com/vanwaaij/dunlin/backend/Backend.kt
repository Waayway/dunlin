package com.vanwaaij.dunlin.backend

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
import kotlinx.coroutines.flow.Flow

/**
 * The only interface the UI uses. No screen, component or ViewModel may import anything
 * from `backend.fake` or `backend.rust`: swapping the implementation is a one-line change
 * in [com.vanwaaij.dunlin.di.AppContainer].
 *
 * Contract:
 * - nothing throws; every call returns a [BackendResult] and failures carry the message
 *   the UI shows;
 * - the catalogue calls are suspend functions (one answer per call);
 * - player state is a hot [Flow] the backend owns, so the mini player, the player bar and
 *   Now Playing always read the same snapshot;
 * - the AI filter is applied here, not in the UI: a track the backend refuses to play is
 *   still returned by [search] so the user can find it by exact title (decision D4).
 */
interface Backend {

    // ---- catalogue ----

    suspend fun home(): BackendResult<HomeFeed>

    suspend fun search(query: String): BackendResult<SearchResults>

    suspend fun album(id: AlbumId): BackendResult<AlbumDetail>

    suspend fun artist(id: ArtistId): BackendResult<ArtistDetail>

    suspend fun playlist(id: PlaylistId): BackendResult<PlaylistDetail>

    suspend fun library(): BackendResult<Library>

    /** The track menu's "Add to playlist". */
    suspend fun addTracksToPlaylist(playlistId: PlaylistId, trackIds: List<TrackId>): BackendResult<Unit>

    suspend fun history(): BackendResult<List<HistoryEntry>>

    suspend fun lyrics(trackId: TrackId): BackendResult<Lyrics>

    suspend fun setFavorite(trackId: TrackId, favorite: Boolean): BackendResult<Unit>

    // ---- playback ----

    /** The current player snapshot. Always emits once on collection. */
    val playerState: Flow<PlayerState>

    suspend fun play(source: PlaySource): BackendResult<Unit>

    suspend fun resume(): BackendResult<Unit>

    suspend fun pause(): BackendResult<Unit>

    suspend fun seek(ms: Long): BackendResult<Unit>

    suspend fun next(): BackendResult<Unit>

    suspend fun previous(): BackendResult<Unit>

    /** Appends to the user queue, which is played before the context continues. */
    suspend fun enqueue(trackIds: List<TrackId>): BackendResult<Unit>

    /** "Play next" in the track menu: ahead of whatever [enqueue] already queued. */
    suspend fun enqueueNext(trackIds: List<TrackId>): BackendResult<Unit>

    suspend fun removeFromQueue(entryId: String): BackendResult<Unit>

    /**
     * Starts playing the queue entry the snapshot named `entryId`, keeping the rest of
     * both queues intact — unlike [play] with [PlaySource.SingleTrack], which loads a
     * fresh one-track queue and drops everything else.
     */
    suspend fun jumpTo(entryId: String): BackendResult<Unit>

    /** The "Clear" on the "Next in queue" header: empties the user queue only. */
    suspend fun clearUserQueue(): BackendResult<Unit>

    suspend fun setShuffle(mode: ShuffleMode): BackendResult<Unit>

    suspend fun setRepeat(mode: RepeatMode): BackendResult<Unit>

    /** 0..1 along the volume curve, not a decibel value. */
    suspend fun setVolumePosition(position: Float): BackendResult<Unit>

    suspend fun setSleepTimer(timer: SleepTimer): BackendResult<Unit>

    // ---- equalizer (phase 16: a profile per output) ----

    /** The curve actually playing right now: the current output's own profile, or the default. */
    fun effectiveEqualizer(): EqualizerSettings

    /** `Default`'s own curve, whatever is or is not currently overridden for the live output. */
    fun defaultEqualizer(): EqualizerSettings

    /** Every output that has split its own EQ off — and, with `Default`, every editable target. */
    fun outputProfiles(): List<OutputProfile>

    /** What an editor open on `target` should show. */
    fun targetEqualizer(target: EqEditTarget): EqualizerSettings

    suspend fun setTargetEqualizer(target: EqEditTarget, settings: EqualizerSettings): BackendResult<Unit>

    /** "Use a separate EQ for \<output\>": starts from a copy of the default. */
    suspend fun createOutputProfile(output: OutputInfo): BackendResult<Unit>

    /** "Use the default EQ for \<output\>": removes that output's own profile outright. */
    suspend fun removeOutputProfile(key: String): BackendResult<Unit>

    /**
     * Tells the backend which output is in use, from the platform's `AudioManager` route
     * callback. Live state, not persisted — synchronous, so a callback can call it directly.
     */
    fun setActiveOutput(output: OutputInfo?)

    /**
     * The points `settings` resolves to: a named preset's own ten, or the drawn custom
     * curve. One draggable handle per entry.
     *
     * Not the same list as `EqualizerSettings.customPoints`, which is the curve kept
     * *behind* a named preset so that Flat stays an A/B switch — see
     * `Core::eq_points` (phase 18).
     */
    fun eqPoints(settings: EqualizerSettings): List<EqPoint>

    /** The response curve `settings` draws, at `count` log-spaced frequencies, at `sampleRateHz`. */
    fun eqResponseCurve(settings: EqualizerSettings, sampleRateHz: Int, count: Int): List<Double>

    /** The bands' own loudest point, in dB — the clip-warning question. */
    fun eqPeakBoostDb(settings: EqualizerSettings): Double

    /** The one-click "auto preamp" answer for `settings`. */
    fun eqAutoPreampDb(settings: EqualizerSettings): Float

    // ---- session ----

    /**
     * Where the sign-in is, right now. Synchronous because the backend already holds it
     * and the shell needs it to decide its first screen; the login screen re-reads it
     * after every step rather than subscribing, because the steps are user-driven.
     */
    fun loginStatus(): LoginStatus

    /**
     * Loads a stored session from the platform's secret store. Local only — no network —
     * so it is safe to call before the first frame. Call it once on start, then decide
     * between the catalogue and the login screen.
     */
    suspend fun restoreSession(): BackendResult<Unit>

    /** Device-code sign-in, the primary flow: moves to [LoginStatus.AwaitingDeviceCode]. */
    suspend fun startDeviceLogin(): BackendResult<Unit>

    /** One poll of the device-code flow. Still awaiting is not a failure. */
    suspend fun pollDeviceLogin(): BackendResult<Unit>

    /**
     * How fast [pollDeviceLogin] may be called and how long the shown code lives. Read
     * after [startDeviceLogin], because that is when the server's numbers arrive; the
     * login screen must never invent them.
     */
    fun deviceLoginTiming(): DeviceLoginTiming

    /** PKCE sign-in (hi-res): moves to [LoginStatus.AwaitingBrowser]. */
    suspend fun startLogin(): BackendResult<Unit>

    /** Finishes [startLogin] with the URL the browser redirect landed on. */
    suspend fun finishLogin(redirectUrl: String): BackendResult<Unit>

    suspend fun logout(): BackendResult<Unit>

    // ---- settings that change what the backend returns ----

    /** Decision D4. Changing it re-filters home, radio and playable lists immediately. */
    suspend fun setAllowAiTracks(allow: Boolean): BackendResult<Unit>

    /**
     * The backend's own answer for the D4 switch, so the Settings toggle cannot disagree
     * with what the backend is actually doing.
     */
    fun allowAiTracks(): Boolean

    /**
     * D17/phase 22a: fetch the current and next track ahead of time into a temporary
     * spool file, so a weak connection does not interrupt playback. Takes effect from the
     * next track resolved on.
     */
    suspend fun setBufferAhead(ahead: BufferAhead): BackendResult<Unit>

    /** The backend's own answer, so the Settings row cannot disagree with it. */
    fun bufferAhead(): BufferAhead

    /**
     * F-2: what the stream resolver targets. Applies from the next stream resolve on —
     * the track already playing keeps the quality it was resolved at.
     */
    suspend fun setQuality(quality: Quality): BackendResult<Unit>

    /** The backend's own answer, so the Settings row cannot disagree with it. */
    fun quality(): Quality

    /**
     * Phase 25/D18: when the queue runs out (repeat off, nothing queued after the
     * current track), keep playing recommendations seeded from it instead of
     * stopping. Takes effect from the next queue end on.
     */
    suspend fun setAutoplay(enabled: Boolean): BackendResult<Unit>

    /** The backend's own answer, so the Settings toggle cannot disagree with it. */
    fun autoplay(): Boolean

    /**
     * D17/phase 22b: keep a complete copy of a track played to the end (or past
     * halfway) in this device's private storage, up to the chosen size, so it plays
     * again with no network at all. Lowering the limit while it is already running
     * evicts straight away.
     */
    suspend fun setAudioCache(settings: AudioCacheSettings): BackendResult<Unit>

    /** The backend's own answer, so the Settings row cannot disagree with it. */
    fun audioCache(): AudioCacheSettings

    /** How much the local track cache currently holds, for Settings and Diagnostics. */
    fun audioCacheUsage(): AudioCacheUsage

    /** Empties the local track cache. Tracks are cached again the next time they play through. */
    suspend fun clearAudioCache(): BackendResult<Unit>

    /**
     * F-24: how long the next track overlaps the one playing, in seconds (0 is
     * gapless). Applies from the next track boundary on.
     */
    suspend fun setCrossfadeSecs(secs: Int): BackendResult<Unit>

    /** The backend's own answer, so the Settings row cannot disagree with it. */
    fun crossfadeSecs(): Int

    /**
     * F-24: changes playback speed immediately, audibly, with the pitch following it.
     * Transport rather than a setting: not persisted, same reasoning as the desktop's
     * speed menu — every fresh launch starts at normal speed.
     */
    suspend fun setSpeed(speed: Float): BackendResult<Unit>

    // ---- diagnostics ----

    /**
     * How much the network side has had to wait since the player started, for Settings
     * > Developer > Diagnostics — the counterpart to the audio sink's own underrun count
     * (D17/phase 22a). All zero on the fake backend.
     */
    fun networkStats(): NetworkStats
}
