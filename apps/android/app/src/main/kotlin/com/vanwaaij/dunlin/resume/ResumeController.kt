package com.vanwaaij.dunlin.resume

import com.vanwaaij.dunlin.backend.Backend
import com.vanwaaij.dunlin.backend.valueOrNull
import com.vanwaaij.dunlin.car.CarLog
import com.vanwaaij.dunlin.domain.AlbumId
import com.vanwaaij.dunlin.domain.ArtistId
import com.vanwaaij.dunlin.domain.PlaySource
import com.vanwaaij.dunlin.domain.isSignedIn
import com.vanwaaij.dunlin.domain.PlaylistId
import com.vanwaaij.dunlin.domain.RepeatMode
import com.vanwaaij.dunlin.domain.ShuffleMode
import com.vanwaaij.dunlin.domain.TrackId
import com.vanwaaij.dunlin.playback.FadeRamp
import com.vanwaaij.dunlin.playback.PlaybackEnvironment
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.first

/** What a resume request did, so the caller can also restore a paused session. */
data class ResumeOutcome(
    val decision: ResumeDecision,
    /** The stored session, whether or not it was played; null when nothing was stored. */
    val stored: ResumeSession?,
)

/**
 * The same decision as [ResumeOutcome], resolved into a playlist but **not played** — for
 * `MediaSession.Callback.onPlaybackResumption`, where Media3 itself prepares and starts
 * what the callback returns. Starting playback here as well would load the queue twice.
 */
data class ResumePlan(
    val decision: ResumeDecision,
    val stored: ResumeSession?,
    val tracks: List<ResumeTrack>,
    val startIndex: Int,
    val positionMs: Long,
    val shuffle: ShuffleMode,
    val repeat: RepeatMode,
)

/**
 * The one code path every resume request runs through: Android Auto's play, a Bluetooth
 * media button, the system's resumption notification, and the "Test resume now" button in
 * Settings all end up here, which is what makes that button a real test rather than a
 * second implementation.
 *
 * It reads the store, gathers the few live facts ([PlaybackEnvironment]), asks the pure
 * [ResumePolicy] what to do, writes the answer to the [ResumeLog] — and only then touches
 * the backend. Everything about *why* is in the policy; everything about *how* is here.
 */
class ResumeController(
    private val backend: Backend,
    private val store: ResumeStore,
    private val settings: () -> ResumeSettings,
    private val environment: PlaybackEnvironment,
    private val resumeLog: ResumeLog,
    private val clock: () -> Long,
    private val log: CarLog = CarLog.None,
) {

    suspend fun resume(requestedBy: String, forPlayback: Boolean = true): ResumeOutcome {
        val (decision, stored) = decide(requestedBy, forPlayback)
        if (decision is ResumeDecision.Play) {
            start(decision)
        } else {
            environment.abandonAudioFocus()
        }
        return ResumeOutcome(decision, stored)
    }

    /**
     * The decision plus the resolved queue, for the `onPlaybackResumption` path. Nothing
     * is played; the caller hands the result back to Media3, which prepares and starts it.
     */
    suspend fun plan(requestedBy: String, forPlayback: Boolean): ResumePlan {
        val (decision, stored) = decide(requestedBy, forPlayback)
        if (decision !is ResumeDecision.Play) {
            return ResumePlan(
                decision = decision,
                stored = stored,
                tracks = emptyList(),
                startIndex = 0,
                positionMs = 0,
                shuffle = stored?.shuffle ?: ShuffleMode.Off,
                repeat = stored?.repeat ?: RepeatMode.Off,
            )
        }
        return when (val target = decision.target) {
            is ResumeTarget.StoredSession -> ResumePlan(
                decision = decision,
                stored = stored,
                tracks = target.session.queue,
                startIndex = target.session.currentIndex,
                positionMs = target.session.positionMs,
                shuffle = target.session.shuffle,
                repeat = target.session.repeat,
            )

            else -> {
                val tracks = resolve(target)
                ResumePlan(
                    decision = decision,
                    stored = stored,
                    tracks = tracks,
                    startIndex = 0,
                    positionMs = 0,
                    shuffle = if (target == ResumeTarget.ShuffleFavorites) {
                        ShuffleMode.Tracks
                    } else {
                        stored?.shuffle ?: ShuffleMode.Off
                    },
                    repeat = stored?.repeat ?: RepeatMode.Off,
                )
            }
        }
    }

    private suspend fun decide(requestedBy: String, forPlayback: Boolean): Pair<ResumeDecision, ResumeSession?> {
        val current = settings()
        val stored = store.read()
        val signedIn = backend.loginStatus().isSignedIn
        val inputs = ResumeInputs(
            settings = current,
            stored = stored,
            nowEpochMs = clock(),
            // Only ask for focus when a request could actually start audio — which a
            // signed-out app never can, so it must not take focus off whatever is playing.
            canTakeAudioFocus = !forPlayback || (signedIn && environment.requestAudioFocus()),
            inCall = environment.isInCall(),
            forPlayback = forPlayback,
            history = if (stored == null) historyTrack() else null,
            historyAtEpochMs = if (stored == null) historyAt() else 0,
            hasFavorites = if (needsFavorites(current)) favorites().isNotEmpty() else true,
            signedIn = signedIn,
        )
        val decision = ResumePolicy.decide(inputs)
        resumeLog.record(
            ResumeLogEntry(
                atEpochMs = inputs.nowEpochMs,
                requestedBy = requestedBy,
                verdict = decision.verdict,
                reason = decision.reason,
            ),
        )
        return decision to stored
    }

    /** Resolves a non-stored target into the metadata snapshot Media3 wants back. */
    private suspend fun resolve(target: ResumeTarget): List<ResumeTrack> = when (target) {
        is ResumeTarget.StoredSession -> target.session.queue
        is ResumeTarget.ContextFromStart -> when (target.context.kind) {
            ResumeContextKind.Album -> albumTracks(target.context.id)
            ResumeContextKind.Playlist -> playlistTracks(target.context.id)
            else -> emptyList()
        }
        is ResumeTarget.ChosenPlaylist -> playlistTracks(target.playlistId)
        ResumeTarget.ShuffleFavorites -> favoriteTracks()
        is ResumeTarget.RadioFromTrack -> artistTracks(target.artistId)
        is ResumeTarget.HistoryTrack -> listOf(target.track)
    }

    /** What Settings shows as "Will resume: …". */
    suspend fun storedSession(): ResumeSession? = store.read()

    suspend fun clearStoredSession() {
        store.clear()
    }

    private suspend fun start(decision: ResumeDecision.Play) {
        val fadeTarget = if (decision.fadeSeconds > 0) {
            val before = backend.playerState.first().volumePosition
            backend.setVolumePosition(0f)
            before
        } else {
            null
        }

        when (val target = decision.target) {
            is ResumeTarget.StoredSession -> playStored(target.session)
            is ResumeTarget.ContextFromStart -> playContext(target.context)
            is ResumeTarget.ChosenPlaylist -> backend.play(PlaySource.Playlist(PlaylistId(target.playlistId)))
            ResumeTarget.ShuffleFavorites -> playShuffledFavorites()
            is ResumeTarget.RadioFromTrack -> backend.play(
                PlaySource.ArtistTopTracks(ArtistId(target.artistId), startAt = TrackId(target.trackId)),
            )
            is ResumeTarget.HistoryTrack -> backend.play(
                PlaySource.Album(AlbumId(target.track.albumId), startAt = TrackId(target.track.trackId)),
            )
        }

        if (fadeTarget != null) {
            FadeRamp.steps(decision.fadeSeconds, fadeTarget).forEach { step ->
                backend.setVolumePosition(step)
                delay(FadeRamp.STEP_MS)
            }
        }
        log.log("resume: started (${decision.reason})")
    }

    /**
     * Exactly where he left off: the modes go on **before** the queue is loaded (the
     * backend orders a queue by the shuffle mode in force when it loads), and the position
     * goes on after.
     */
    private suspend fun playStored(session: ResumeSession) {
        applyModes(session)
        val remaining = session.queue.drop(session.currentIndex)
        val head = remaining.firstOrNull() ?: return
        backend.play(
            PlaySource.Tracks(
                ids = remaining.map { TrackId(it.trackId) },
                label = session.context.label,
                startAt = TrackId(head.trackId),
            ),
        )
        if (session.positionMs > 0) backend.seek(session.positionMs)
    }

    private suspend fun playContext(context: ResumeContext) {
        when (context.kind) {
            ResumeContextKind.Album -> backend.play(PlaySource.Album(AlbumId(context.id)))
            ResumeContextKind.Playlist -> backend.play(PlaySource.Playlist(PlaylistId(context.id)))
            ResumeContextKind.Artist, ResumeContextKind.Radio ->
                backend.play(PlaySource.ArtistTopTracks(ArtistId(context.id)))
            ResumeContextKind.Tracks, ResumeContextKind.None -> Unit
        }
    }

    private suspend fun playShuffledFavorites() {
        val favorites = favorites()
        if (favorites.isEmpty()) return
        backend.setShuffle(ShuffleMode.Tracks)
        backend.play(PlaySource.Tracks(ids = favorites, label = "Favourites"))
    }

    private suspend fun applyModes(session: ResumeSession) {
        backend.setShuffle(session.shuffle)
        backend.setRepeat(session.repeat)
    }

    private fun needsFavorites(settings: ResumeSettings) =
        settings.choice == ResumeChoice.ShuffleFavorites

    private suspend fun favorites(): List<TrackId> =
        backend.library().valueOrNull()?.favoriteTracks?.map { it.id }.orEmpty()

    private suspend fun favoriteTracks(): List<ResumeTrack> =
        backend.library().valueOrNull()?.favoriteTracks?.map { ResumeSnapshot.trackOf(it) }.orEmpty()

    private suspend fun albumTracks(id: String): List<ResumeTrack> =
        backend.album(AlbumId(id)).valueOrNull()?.tracks?.map { ResumeSnapshot.trackOf(it) }.orEmpty()

    private suspend fun playlistTracks(id: String): List<ResumeTrack> =
        backend.playlist(PlaylistId(id)).valueOrNull()?.tracks?.map { ResumeSnapshot.trackOf(it) }.orEmpty()

    private suspend fun artistTracks(id: String): List<ResumeTrack> =
        backend.artist(ArtistId(id)).valueOrNull()?.topTracks?.map { ResumeSnapshot.trackOf(it) }.orEmpty()

    private suspend fun historyTrack(): ResumeTrack? {
        val entry = backend.history().valueOrNull()?.firstOrNull() ?: return null
        val track = entry.track
        return ResumeTrack(
            trackId = track.id.value,
            title = track.title,
            artist = track.artistName,
            album = track.albumTitle,
            artistId = track.artistId.value,
            albumId = track.albumId.value,
            durationMs = track.durationMs,
            artworkUri = track.coverUrl,
            fromUserQueue = false,
        )
    }

    private suspend fun historyAt(): Long =
        (backend.history().valueOrNull()?.firstOrNull()?.playedAtEpochSecond ?: 0L) * 1000L
}
