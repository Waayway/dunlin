package com.vanwaaij.dunlin.playback

import android.os.Looper
import androidx.media3.common.MediaItem
import androidx.media3.common.Player
import androidx.media3.common.SimpleBasePlayer
import androidx.media3.common.util.UnstableApi
import com.google.common.util.concurrent.ListenableFuture
import com.google.common.util.concurrent.SettableFuture
import com.vanwaaij.dunlin.backend.Backend
import com.vanwaaij.dunlin.car.CarLog
import com.vanwaaij.dunlin.domain.PlaySource
import com.vanwaaij.dunlin.domain.PlayerState
import com.vanwaaij.dunlin.domain.Track
import com.vanwaaij.dunlin.domain.TrackId
import com.vanwaaij.dunlin.resume.ResumeSession
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.collect
import kotlinx.coroutines.launch

/**
 * The media session's `Player`, implemented over the existing [Backend]. It owns no
 * playback of its own: it *reflects* `Backend.playerState` and *forwards* every command,
 * which is what keeps the car display, the notification, the lock screen and the Compose
 * UI showing one truth (phase 9b's narrow player slices read the same flow).
 *
 * Two states can be shown:
 *
 * 1. the live backend state, whenever the backend has a current track;
 * 2. a **restored** state ([restore]) — the stored queue, item and position, PAUSED —
 *    when the service was started by a resume request and the backend has nothing loaded.
 *    This is what makes Android Auto show the last track with a play button instead of an
 *    empty session, and it is why [handleSetPlayWhenReady] routes "play with no item" to
 *    the resume path rather than to `Backend.resume()`.
 *
 * `SimpleBasePlayer` does the hard part: it turns [getState] into a `Timeline`, keeps
 * listeners informed and applies a placeholder state while a command is in flight. All
 * this class has to do is be honest about the state and call [invalidateState] whenever
 * the backend emits.
 */
@UnstableApi
class DunlinPlayer(
    private val backend: Backend,
    private val scope: CoroutineScope,
    /** "Play" with nothing loaded: the resume path, not a plain resume. */
    private val onResumeRequest: suspend () -> Unit,
    private val onRelease: () -> Unit,
    private val log: CarLog = CarLog.None,
    looper: Looper = Looper.getMainLooper(),
) : SimpleBasePlayer(looper) {

    private var snapshot: PlayerState = PlayerState()
    private var restored: ResumeSession? = null
    private var collection: Job? = null

    /** What the session's custom commands act on — the heart, for now. Null with nothing
     * loaded, including while only a restored, paused session is shown. */
    val currentTrack: Track? get() = snapshot.current

    /** Starts reflecting the backend. Must be called on the player's looper. */
    fun start() {
        if (collection != null) return
        collection = scope.launch {
            backend.playerState.collect { state ->
                snapshot = state
                if (state.current != null) restored = null
                invalidateState()
            }
        }
    }

    /**
     * Shows [session] as a ready-but-paused session. Called before Android Auto or the
     * system asks anything, so the session is never empty when something is resumable.
     */
    fun restore(session: ResumeSession?) {
        restored = session?.takeIf { !it.isEmpty }
        log.log("player: restored ${restored?.queue?.size ?: 0} tracks, paused")
        invalidateState()
    }

    override fun getState(): State {
        val builder = State.Builder().setAvailableCommands(PlayerCommands.ALL)
        val live = snapshot
        val current = live.current
        if (current != null) {
            val playlist = LivePlaylist.of(live)
            return builder
                .setPlaylist(playlist)
                .setCurrentMediaItemIndex(0)
                .setPlayWhenReady(
                    TransportMapping.playWhenReady(live.status),
                    Player.PLAY_WHEN_READY_CHANGE_REASON_USER_REQUEST,
                )
                .setPlaybackState(TransportMapping.playbackState(live.status, hasItem = true))
                .setContentPositionMs(
                    if (live.isPlaying) {
                        PositionSupplier.getExtrapolating(live.positionMs, 1f)
                    } else {
                        PositionSupplier.getConstant(live.positionMs)
                    },
                )
                .setShuffleModeEnabled(TransportMapping.shuffleTo(live.shuffle))
                .setRepeatMode(TransportMapping.repeatTo(live.repeat))
                .setVolume(live.volumePosition)
                .build()
        }

        val stored = restored
        if (stored != null && !stored.isEmpty) {
            return builder
                .setPlaylist(RestoredPlaylist.of(stored))
                .setCurrentMediaItemIndex(stored.currentIndex)
                // PAUSED, never playing: Android Auto decides when music starts.
                .setPlayWhenReady(false, Player.PLAY_WHEN_READY_CHANGE_REASON_USER_REQUEST)
                .setPlaybackState(Player.STATE_READY)
                .setContentPositionMs(PositionSupplier.getConstant(stored.positionMs))
                .setShuffleModeEnabled(TransportMapping.shuffleTo(stored.shuffle))
                .setRepeatMode(TransportMapping.repeatTo(stored.repeat))
                .build()
        }

        return builder.setPlaybackState(Player.STATE_IDLE).build()
    }

    override fun handlePrepare(): ListenableFuture<*> = done()

    override fun handleSetPlayWhenReady(playWhenReady: Boolean): ListenableFuture<*> = run {
        when {
            !playWhenReady -> backend.pause()
            // "Play" with nothing loaded means "resume the last content" — the Android Auto
            // and media-button contract (onPlay with no item).
            snapshot.current == null -> onResumeRequest()
            else -> backend.resume()
        }
    }

    override fun handleStop(): ListenableFuture<*> = run { backend.pause() }

    override fun handleRelease(): ListenableFuture<*> {
        onRelease()
        collection?.cancel()
        collection = null
        return done()
    }

    override fun handleSetRepeatMode(repeatMode: Int): ListenableFuture<*> = run {
        backend.setRepeat(TransportMapping.repeatFrom(repeatMode))
    }

    override fun handleSetShuffleModeEnabled(shuffleModeEnabled: Boolean): ListenableFuture<*> = run {
        backend.setShuffle(TransportMapping.shuffleFrom(shuffleModeEnabled, snapshot.shuffle))
    }

    /** The two-argument overload: the one-argument `handleSetVolume` is deprecated. */
    override fun handleSetVolume(volume: Float, volumeOperationType: Int): ListenableFuture<*> = run {
        backend.setVolumePosition(volume)
    }

    override fun handleSeek(mediaItemIndex: Int, positionMs: Long, seekCommand: Int): ListenableFuture<*> = run {
        when (seekCommand) {
            Player.COMMAND_SEEK_TO_NEXT, Player.COMMAND_SEEK_TO_NEXT_MEDIA_ITEM -> backend.next()
            Player.COMMAND_SEEK_TO_PREVIOUS, Player.COMMAND_SEEK_TO_PREVIOUS_MEDIA_ITEM -> backend.previous()
            Player.COMMAND_SEEK_TO_MEDIA_ITEM -> skipToQueueItem(mediaItemIndex, positionMs)
            else -> backend.seek(positionMs)
        }
    }

    override fun handleSetMediaItems(
        mediaItems: List<MediaItem>,
        startIndex: Int,
        startPositionMs: Long,
    ): ListenableFuture<*> = run {
        val source = sourceFor(mediaItems, startIndex)
        if (source != null) {
            backend.play(source)
            if (startPositionMs > 0) backend.seek(startPositionMs)
        } else {
            log.log("player: setMediaItems with ${mediaItems.size} unrecognised ids, ignored")
        }
    }

    override fun handleAddMediaItems(index: Int, mediaItems: List<MediaItem>): ListenableFuture<*> = run {
        val ids = mediaItems.mapNotNull { trackIdOf(it) }
        if (ids.isNotEmpty()) backend.enqueue(ids)
    }

    override fun handleRemoveMediaItems(fromIndex: Int, toIndex: Int): ListenableFuture<*> = run {
        // Index 0 is the current track; the rest are queue entries the backend owns by id.
        val entries = (snapshot.userQueue + snapshot.contextQueue)
        for (index in fromIndex until toIndex) {
            entries.getOrNull(index - 1)?.let { backend.removeFromQueue(it.entryId) }
        }
    }

    /**
     * Jumping to an arbitrary queue entry: the `Backend` has no "skip to index", so the
     * remaining queue is replayed as an explicit track list starting at the chosen entry.
     * That is the same mechanism the search and history screens already use.
     */
    private suspend fun skipToQueueItem(mediaItemIndex: Int, positionMs: Long) {
        val queue = LivePlaylist.trackIds(snapshot)
        val target = queue.getOrNull(mediaItemIndex) ?: return
        if (mediaItemIndex == 0) {
            backend.seek(positionMs.coerceAtLeast(0))
            return
        }
        backend.play(
            PlaySource.Tracks(
                ids = queue.drop(mediaItemIndex).map { TrackId(it) },
                label = snapshot.contextLabel,
                startAt = TrackId(target),
            ),
        )
        if (positionMs > 0) backend.seek(positionMs)
    }

    private fun sourceFor(mediaItems: List<MediaItem>, startIndex: Int): PlaySource? {
        if (mediaItems.isEmpty()) return null
        val single = mediaItems.singleOrNull()
        if (single != null) {
            val node = MediaIds.decode(single.mediaId)
            if (node != null) return BrowseSources.of(node)
        }
        val ids = mediaItems.mapNotNull { trackIdOf(it) }
        if (ids.isEmpty()) return null
        val startAt = ids.getOrNull(startIndex) ?: ids.first()
        return PlaySource.Tracks(ids = ids, label = "", startAt = startAt)
    }

    private fun trackIdOf(item: MediaItem): TrackId? =
        (MediaIds.decode(item.mediaId) as? MediaNode.Track)?.let { TrackId(it.id) }

    private fun done(): ListenableFuture<*> = SettableFuture.create<Any?>().also { it.set(null) }

    /**
     * Runs a backend call and completes the future when it is done, so Media3 keeps its
     * placeholder state exactly as long as the command takes. `finally` matters: if the
     * scope is cancelled mid-command, an unset future would freeze the session's state.
     */
    private fun run(block: suspend () -> Unit): ListenableFuture<*> {
        val future = SettableFuture.create<Any?>()
        scope.launch {
            try {
                block()
            } finally {
                future.set(null)
            }
        }
        return future
    }
}
