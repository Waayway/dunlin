package com.vanwaaij.dunlin.ui.screens

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.vanwaaij.dunlin.backend.Backend
import com.vanwaaij.dunlin.backend.BackendResult
import com.vanwaaij.dunlin.domain.Library
import com.vanwaaij.dunlin.domain.SortKey
import com.vanwaaij.dunlin.domain.SortOrder
import com.vanwaaij.dunlin.domain.TrackId
import com.vanwaaij.dunlin.domain.TrackSorting
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch

/** Collection: favorites, albums, artists and playlists. Favorites carry their own sort. */
class CollectionViewModel(private val backend: Backend) : ViewModel() {

    private val _state = MutableStateFlow<BackendResult<Library>>(BackendResult.Loading)
    val state: StateFlow<BackendResult<Library>> = _state.asStateFlow()

    // Favorites have no manual order, so the default key is Title, not PlaylistOrder.
    private val _sort = MutableStateFlow(SortOrder(key = SortKey.Title))
    val sort: StateFlow<SortOrder> = _sort.asStateFlow()

    init {
        load()
    }

    fun load() {
        _state.value = BackendResult.Loading
        viewModelScope.launch { _state.value = backend.library() }
    }

    fun setSort(order: SortOrder) {
        _sort.value = order
    }

    fun sortedFavorites(library: Library) = TrackSorting.sort(library.favoriteTracks, _sort.value)

    fun toggleFavorite(id: TrackId, favorite: Boolean) {
        viewModelScope.launch {
            backend.setFavorite(id, favorite)
            _state.value = backend.library()
        }
    }
}
