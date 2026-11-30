package com.vanwaaij.dunlin.ui.screens

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.vanwaaij.dunlin.backend.Backend
import com.vanwaaij.dunlin.backend.BackendResult
import com.vanwaaij.dunlin.domain.HistoryEntry
import com.vanwaaij.dunlin.domain.SortKey
import com.vanwaaij.dunlin.domain.SortOrder
import com.vanwaaij.dunlin.domain.TrackSorting
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch

/** Listening history, newest first, sortable with the same sheet as the other lists. */
class HistoryViewModel(private val backend: Backend) : ViewModel() {

    private val _state = MutableStateFlow<BackendResult<List<HistoryEntry>>>(BackendResult.Loading)
    val state: StateFlow<BackendResult<List<HistoryEntry>>> = _state.asStateFlow()

    private val _sort = MutableStateFlow(SortOrder(key = SortKey.Title))
    val sort: StateFlow<SortOrder> = _sort.asStateFlow()

    init {
        load()
    }

    fun load() {
        _state.value = BackendResult.Loading
        viewModelScope.launch { _state.value = backend.history() }
    }

    fun setSort(order: SortOrder) {
        _sort.value = order
    }

    fun sortedTracks(entries: List<HistoryEntry>) =
        TrackSorting.sort(entries.map { it.track }, _sort.value)
}
