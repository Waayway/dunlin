package com.vanwaaij.dunlin.ui.screens

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.vanwaaij.dunlin.backend.Backend
import com.vanwaaij.dunlin.backend.BackendResult
import com.vanwaaij.dunlin.domain.ArtistDetail
import com.vanwaaij.dunlin.domain.ArtistId
import com.vanwaaij.dunlin.domain.TrackId
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch

/** The artist page: top tracks and albums. */
class ArtistViewModel(
    private val backend: Backend,
    private val artistId: ArtistId,
) : ViewModel() {

    private val _state = MutableStateFlow<BackendResult<ArtistDetail>>(BackendResult.Loading)
    val state: StateFlow<BackendResult<ArtistDetail>> = _state.asStateFlow()

    init {
        load()
    }

    fun load() {
        _state.value = BackendResult.Loading
        viewModelScope.launch { _state.value = backend.artist(artistId) }
    }

    fun toggleFavorite(id: TrackId, favorite: Boolean) {
        viewModelScope.launch {
            backend.setFavorite(id, favorite)
            _state.value = backend.artist(artistId)
        }
    }
}
