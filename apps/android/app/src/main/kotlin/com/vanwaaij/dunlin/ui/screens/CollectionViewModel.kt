package com.vanwaaij.dunlin.ui.screens

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.vanwaaij.dunlin.backend.Backend
import com.vanwaaij.dunlin.backend.BackendResult
import com.vanwaaij.dunlin.domain.Library
import com.vanwaaij.dunlin.domain.SortKey
import com.vanwaaij.dunlin.domain.SortOrder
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

    // Held here rather than in the screen's own `remember` (D-25): a tab chosen on this
    // page must survive navigating to an album or an artist and back, and this is what
    // the nav graph already keeps alive across that round trip.
    private val _tab = MutableStateFlow(CollectionTab.Tracks)
    val tab: StateFlow<CollectionTab> = _tab.asStateFlow()

    private val _refreshing = MutableStateFlow(false)
    val refreshing: StateFlow<Boolean> = _refreshing.asStateFlow()

    init {
        load()
    }

    /** `silently`: a reload triggered by returning to this page, or by a pull-to-refresh,
     * keeps the rows already on screen instead of flashing the loading skeleton (D-8). */
    fun load(silently: Boolean = false) {
        if (!silently || _state.value !is BackendResult.Ok) {
            _state.value = BackendResult.Loading
        }
        viewModelScope.launch {
            _refreshing.value = silently
            _state.value = backend.library()
            _refreshing.value = false
        }
    }

    fun setSort(order: SortOrder) {
        _sort.value = order
    }

    fun setTab(tab: CollectionTab) {
        _tab.value = tab
    }

    fun sortedFavorites(library: Library) = TrackSorting.sort(library.favoriteTracks, _sort.value)
}
