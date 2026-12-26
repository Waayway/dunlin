package com.vanwaaij.dunlin.ui.screens

import androidx.compose.runtime.Stable
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.vanwaaij.dunlin.backend.Backend
import com.vanwaaij.dunlin.backend.BackendResult
import com.vanwaaij.dunlin.domain.PlaySource
import com.vanwaaij.dunlin.domain.PlayerState
import com.vanwaaij.dunlin.domain.PlaylistId
import com.vanwaaij.dunlin.domain.RepeatMode
import com.vanwaaij.dunlin.domain.ShuffleMode
import com.vanwaaij.dunlin.domain.SleepTimer
import com.vanwaaij.dunlin.domain.TrackId
import com.vanwaaij.dunlin.ui.feedback.ActionFeedback
import com.vanwaaij.dunlin.ui.feedback.UserAction
import com.vanwaaij.dunlin.ui.feedback.reportFailure
import com.vanwaaij.dunlin.ui.player.PlaybackPosition
import com.vanwaaij.dunlin.ui.player.QueueState
import com.vanwaaij.dunlin.ui.player.TransportState
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.launch

/**
 * The transport, shared by the mini player, the player bar, Now Playing and the Queue page.
 * It is the only ViewModel that survives navigation, which is why the player never resets
 * when the user changes page.
 *
 * It does **not** expose the whole [PlayerState]. The backend replaces that snapshot on
 * every position tick, so a composable collecting it recomposes twice a second even when
 * only the position moved — which is what made every screen with a track list feel slow.
 * Instead there are four narrow flows, each with `distinctUntilChanged` in front of it:
 * [transport] for the buttons and the track line, [queue] for the queue page,
 * [currentTrackId] for the one highlighted row in a list, and [position] for the seek bar.
 * Only [position] emits on a tick.
 *
 * Failures (including "AI tracks are off: turn on to play") go to [ActionFeedback], which
 * is the app's one snackbar queue: de-duplicated, logged under `DunlinAction`, and with a
 * Retry on the actions where repeating the call cannot do the work twice. Before phase 9k
 * this was a `message` field of its own that the shell watched, which meant two snackbar
 * mechanisms, no log line and no retry.
 */
@Stable
class PlayerViewModel(
    private val backend: Backend,
    private val feedback: ActionFeedback,
) : ViewModel() {

    /**
     * The upstream snapshot, collected eagerly: the commands below read `.value` to decide
     * what to do next, and a `WhileSubscribed` flow with no collector would hand them a
     * stale default.
     */
    private val snapshot: StateFlow<PlayerState> = backend.playerState
        .stateIn(viewModelScope, SharingStarted.Eagerly, PlayerState())

    /** Everything a player surface draws except the position. */
    val transport: StateFlow<TransportState> = slice(TransportState.of(snapshot.value), TransportState::of)

    /** The queue page's three sections. */
    val queue: StateFlow<QueueState> = slice(QueueState.of(snapshot.value), QueueState::of)

    /** Which row a track list should highlight — a track id changes far less often than a tick. */
    val currentTrackId: StateFlow<TrackId?> = slice(snapshot.value.current?.id) { it.current?.id }

    /**
     * Just the play/pause bit, for the leaves that only need that: the equalizer bars on
     * the playing row (through `LocalIsPlaying`). A `Boolean` slice changes when playback
     * starts or stops and at no other time.
     */
    val isPlaying: StateFlow<Boolean> =
        slice(TransportState.of(snapshot.value).isPlaying) { TransportState.of(it).isPlaying }

    /** The only slice that moves on every tick. Read it through a lambda, in a leaf. */
    val position: StateFlow<PlaybackPosition> =
        slice(PlaybackPosition.of(snapshot.value), PlaybackPosition::of)

    /**
     * A refusal the UI itself decided, not the backend: tapping a row the AI filter has
     * blocked (decision D4). It is a refused play, so it is worded and queued as one.
     */
    fun report(text: String) {
        feedback.failed(UserAction.Play, reason = text)
    }

    fun play(source: PlaySource) = run(UserAction.Play) { backend.play(source) }

    fun playPause() = run(UserAction.PlayPause) {
        if (snapshot.value.isPlaying) backend.pause() else backend.resume()
    }

    fun next() = run(UserAction.Skip) { backend.next() }

    fun previous() = run(UserAction.Skip) { backend.previous() }

    fun seek(ms: Long) = run(UserAction.Seek) { backend.seek(ms) }

    fun enqueue(ids: List<TrackId>) = run(UserAction.Enqueue) { backend.enqueue(ids) }

    /** "Play next" in the track menu: ahead of whatever [enqueue] already queued. */
    fun playNext(ids: List<TrackId>) = run(UserAction.PlayNext) { backend.enqueueNext(ids) }

    /** "Add to playlist" in the track menu. */
    fun addToPlaylist(playlistId: PlaylistId, trackId: TrackId) =
        run(UserAction.AddToPlaylist) { backend.addTracksToPlaylist(playlistId, listOf(trackId)) }

    fun removeFromQueue(entryId: String) =
        run(UserAction.RemoveFromQueue) { backend.removeFromQueue(entryId) }

    /** Tapping a queue row: starts playing that entry, keeping the rest of both queues. */
    fun jumpTo(entryId: String) = run(UserAction.JumpInQueue) { backend.jumpTo(entryId) }

    /** The "Clear" on "Next in queue": empties the user queue, leaving the rest playing. */
    fun clearUserQueue() = run(UserAction.ClearUserQueue) { backend.clearUserQueue() }

    fun setSleepTimer(timer: SleepTimer) =
        run(UserAction.SetSleepTimer) { backend.setSleepTimer(timer) }

    fun setVolumePosition(position: Float) =
        run(UserAction.SetVolume) { backend.setVolumePosition(position) }

    /** Off -> Shuffle -> keep album runs -> keep artist runs -> Off. */
    fun cycleShuffle() = run(UserAction.SetShuffle) {
        val modes = ShuffleMode.entries
        backend.setShuffle(modes[(modes.indexOf(snapshot.value.shuffle) + 1) % modes.size])
    }

    /** Used by the "Shuffle" button on a detail page, which arms a mode rather than cycling. */
    fun setShuffle(mode: ShuffleMode) = run(UserAction.SetShuffle) { backend.setShuffle(mode) }

    fun cycleRepeat() = run(UserAction.SetRepeat) {
        val modes = RepeatMode.entries
        backend.setRepeat(modes[(modes.indexOf(snapshot.value.repeat) + 1) % modes.size])
    }

    /**
     * Runs a backend command and reports its failure, so no call site needs a catch and
     * none of them can drop the result. The Retry button repeats this same call —
     * [ActionFeedback] withholds it for the actions that are not idempotent, which is why
     * `enqueue` cannot be retried into two adds.
     */
    private fun run(action: UserAction, call: suspend () -> BackendResult<Unit>) {
        viewModelScope.launch {
            call().reportFailure(feedback, action, retry = { run(action, call) })
        }
    }

    /**
     * One narrow view of [snapshot]: map, drop the repeats, publish. The
     * `distinctUntilChanged` is the whole point — it is what turns a tick that only moved
     * the position into no emission at all for every slice but [position].
     */
    private fun <T> slice(initial: T, select: (PlayerState) -> T): StateFlow<T> = snapshot
        .map(select)
        .distinctUntilChanged()
        .stateIn(viewModelScope, SharingStarted.WhileSubscribed(STOP_TIMEOUT_MS), initial)

    private companion object {
        const val STOP_TIMEOUT_MS = 5_000L
    }
}
