package com.vanwaaij.dunlin.ui.screens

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
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.launch

/**
 * The transport, shared by the mini player, the player bar, Now Playing and the Queue page.
 * It is the only ViewModel that survives navigation, which is why the player never resets
 * when the user changes page.
 *
 * Failures (including "AI tracks are off: turn on to play") land in [message]; the shell
 * shows them in a snackbar and clears them with [consumeMessage].
 */
class PlayerViewModel(private val backend: Backend) : ViewModel() {

    val state: StateFlow<PlayerState> = backend.playerState
        .stateIn(viewModelScope, SharingStarted.WhileSubscribed(STOP_TIMEOUT_MS), PlayerState())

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
        if (state.value.isPlaying) backend.pause() else backend.resume()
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
        backend.setShuffle(modes[(modes.indexOf(state.value.shuffle) + 1) % modes.size])
    }

    /** Used by the "Shuffle" button on a detail page, which arms a mode rather than cycling. */
    fun setShuffle(mode: ShuffleMode) = run { backend.setShuffle(mode) }

    fun cycleRepeat() = run {
        val modes = RepeatMode.entries
        backend.setRepeat(modes[(modes.indexOf(state.value.repeat) + 1) % modes.size])
    }

    /** Runs a backend call and surfaces its failure message, so no call site needs a catch. */
    private fun run(call: suspend () -> BackendResult<Unit>) {
        viewModelScope.launch {
            val result = call()
            if (result is BackendResult.Failed) _message.value = result.message
        }
    }

    private companion object {
        const val STOP_TIMEOUT_MS = 5_000L
    }
}
