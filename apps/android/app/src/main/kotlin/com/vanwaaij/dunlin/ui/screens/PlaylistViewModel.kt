package com.vanwaaij.dunlin.ui.screens

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.vanwaaij.dunlin.backend.Backend
import com.vanwaaij.dunlin.backend.BackendResult
import com.vanwaaij.dunlin.domain.PlaylistDetail
import com.vanwaaij.dunlin.domain.PlaylistId
import com.vanwaaij.dunlin.domain.SortOrder
import com.vanwaaij.dunlin.domain.TrackId
import com.vanwaaij.dunlin.domain.TrackSorting
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch

/** The playlist page. "Playlist order" is its default sort, as on the desktop. */
class PlaylistViewModel(
    private val backend: Backend,
    private val playlistId: PlaylistId,
) : ViewModel() {

    private val _state = MutableStateFlow<BackendResult<PlaylistDetail>>(BackendResult.Loading)
    val state: StateFlow<BackendResult<PlaylistDetail>> = _state.asStateFlow()

    private val _sort = MutableStateFlow(SortOrder())
    val sort: StateFlow<SortOrder> = _sort.asStateFlow()

    init {
        load()
    }

    fun load() {
        _state.value = BackendResult.Loading
        viewModelScope.launch { _state.value = backend.playlist(playlistId) }
    }

    fun setSort(order: SortOrder) {
        _sort.value = order
    }

    fun sortedTracks(detail: PlaylistDetail) = TrackSorting.sort(detail.tracks, _sort.value)

    fun toggleFavorite(id: TrackId, favorite: Boolean) {
        viewModelScope.launch {
            backend.setFavorite(id, favorite)
            _state.value = backend.playlist(playlistId)
        }
    }
}
