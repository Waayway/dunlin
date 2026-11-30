package com.vanwaaij.dunlin.ui.screens

import androidx.compose.runtime.Stable
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.vanwaaij.dunlin.backend.Backend
import com.vanwaaij.dunlin.backend.BackendResult
import com.vanwaaij.dunlin.domain.PlaySource
import com.vanwaaij.dunlin.domain.PlayerState
import com.vanwaaij.dunlin.domain.RepeatMode
import com.vanwaaij.dunlin.domain.ShuffleMode
import com.vanwaaij.dunlin.domain.SleepTimer
import com.vanwaaij.dunlin.domain.TrackId
import com.vanwaaij.dunlin.ui.player.PlaybackPosition
import com.vanwaaij.dunlin.ui.player.QueueState
import com.vanwaaij.dunlin.ui.player.TransportState
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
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
 * Failures (including "AI tracks are off: turn on to play") land in [message]; the shell
 * shows them in a snackbar and clears them with [consumeMessage].
 */
@Stable
class PlayerViewModel(private val backend: Backend) : ViewModel() {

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

    /** The only slice that moves on every tick. Read it through a lambda, in a leaf. */
    val position: StateFlow<PlaybackPosition> =
        slice(PlaybackPosition.of(snapshot.value), PlaybackPosition::of)

    private val _message = MutableStateFlow<String?>(null)
    val message: StateFlow<String?> = _message.asStateFlow()

    fun consumeMessage() {
        _message.value = null
    }

    fun report(text: String) {
        _message.value = text
    }

    fun play(source: PlaySource) = run { backend.play(source) }

    fun playPause() = run {
        if (snapshot.value.isPlaying) backend.pause() else backend.resume()
    }

    fun next() = run { backend.next() }

    fun previous() = run { backend.previous() }

    fun seek(ms: Long) = run { backend.seek(ms) }

    fun enqueue(ids: List<TrackId>) = run { backend.enqueue(ids) }

    fun removeFromQueue(entryId: String) = run { backend.removeFromQueue(entryId) }

    fun setSleepTimer(timer: SleepTimer) = run { backend.setSleepTimer(timer) }

    fun setVolumePosition(position: Float) = run { backend.setVolumePosition(position) }

    fun toggleFavorite(id: TrackId, favorite: Boolean) = run { backend.setFavorite(id, favorite) }

    /** Off -> Shuffle -> keep album runs -> keep artist runs -> Off. */
    fun cycleShuffle() = run {
        val modes = ShuffleMode.entries
        backend.setShuffle(modes[(modes.indexOf(snapshot.value.shuffle) + 1) % modes.size])
    }

    /** Used by the "Shuffle" button on a detail page, which arms a mode rather than cycling. */
    fun setShuffle(mode: ShuffleMode) = run { backend.setShuffle(mode) }

    fun cycleRepeat() = run {
        val modes = RepeatMode.entries
        backend.setRepeat(modes[(modes.indexOf(snapshot.value.repeat) + 1) % modes.size])
    }

    /** Runs a backend call and surfaces its failure message, so no call site needs a catch. */
    private fun run(call: suspend () -> BackendResult<Unit>) {
        viewModelScope.launch {
            val result = call()
            if (result is BackendResult.Failed) _message.value = result.message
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
