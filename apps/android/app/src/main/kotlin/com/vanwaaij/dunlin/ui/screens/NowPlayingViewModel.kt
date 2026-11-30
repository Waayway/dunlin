package com.vanwaaij.dunlin.ui.screens

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.vanwaaij.dunlin.backend.Backend
import com.vanwaaij.dunlin.backend.BackendResult
import com.vanwaaij.dunlin.domain.Lyrics
import com.vanwaaij.dunlin.domain.TrackId
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch

/**
 * Lyrics for Now Playing. Separate from [PlayerViewModel] so the lyrics request follows the
 * current track without the transport having to know about it.
 */
class NowPlayingViewModel(private val backend: Backend) : ViewModel() {

    private val _lyrics = MutableStateFlow<BackendResult<Lyrics>>(BackendResult.Loading)
    val lyrics: StateFlow<BackendResult<Lyrics>> = _lyrics.asStateFlow()

    private var loadedFor: TrackId? = null

    /** Called when the current track changes; a repeat call for the same track is a no-op. */
    fun loadLyrics(trackId: TrackId?) {
        if (trackId == null) {
            loadedFor = null
            _lyrics.value = BackendResult.Failed("Nothing is playing")
            return
        }
        if (trackId == loadedFor) return
        loadedFor = trackId
        _lyrics.value = BackendResult.Loading
        viewModelScope.launch { _lyrics.value = backend.lyrics(trackId) }
    }

    fun retry() {
        val id = loadedFor ?: return
        loadedFor = null
        loadLyrics(id)
    }
}
