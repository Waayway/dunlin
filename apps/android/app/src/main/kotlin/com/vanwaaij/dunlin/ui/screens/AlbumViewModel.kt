package com.vanwaaij.dunlin.ui.screens

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.vanwaaij.dunlin.backend.Backend
import com.vanwaaij.dunlin.backend.BackendResult
import com.vanwaaij.dunlin.domain.AlbumDetail
import com.vanwaaij.dunlin.domain.AlbumId
import com.vanwaaij.dunlin.domain.SortOrder
import com.vanwaaij.dunlin.domain.TrackId
import com.vanwaaij.dunlin.domain.TrackSorting
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch

/** The album page. Owns its sort order, which is remembered for as long as the page lives. */
class AlbumViewModel(
    private val backend: Backend,
    private val albumId: AlbumId,
) : ViewModel() {

    private val _state = MutableStateFlow<BackendResult<AlbumDetail>>(BackendResult.Loading)
    val state: StateFlow<BackendResult<AlbumDetail>> = _state.asStateFlow()

    private val _sort = MutableStateFlow(SortOrder())
    val sort: StateFlow<SortOrder> = _sort.asStateFlow()

    init {
        load()
    }

    fun load() {
        _state.value = BackendResult.Loading
        viewModelScope.launch { _state.value = backend.album(albumId) }
    }

    fun setSort(order: SortOrder) {
        _sort.value = order
    }

    /** The tracks in the order the list should show them. */
    fun sortedTracks(detail: AlbumDetail) = TrackSorting.sort(detail.tracks, _sort.value)

    fun toggleFavorite(id: TrackId, favorite: Boolean) {
        viewModelScope.launch {
            backend.setFavorite(id, favorite)
            _state.value = backend.album(albumId)
        }
    }
}
