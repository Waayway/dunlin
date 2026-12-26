package com.vanwaaij.dunlin.ui.screens

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.vanwaaij.dunlin.backend.Backend
import com.vanwaaij.dunlin.backend.BackendResult
import com.vanwaaij.dunlin.domain.HistoryEntry
import com.vanwaaij.dunlin.domain.RelativeTime
import com.vanwaaij.dunlin.domain.SortKey
import com.vanwaaij.dunlin.domain.SortOrder
import com.vanwaaij.dunlin.domain.TrackSorting
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch

/** Listening history, newest first, sortable with the same sheet as the other lists. */
class HistoryViewModel(
    private val backend: Backend,
    private val clock: () -> Long = { System.currentTimeMillis() / 1_000 },
) : ViewModel() {

    private val _state = MutableStateFlow<BackendResult<List<HistoryEntry>>>(BackendResult.Loading)
    val state: StateFlow<BackendResult<List<HistoryEntry>>> = _state.asStateFlow()

    // The core already hands history back newest first (D-8); this keeps that order by
    // default instead of re-sorting it by title.
    private val _sort = MutableStateFlow(SortOrder(key = SortKey.RecentlyPlayed))
    val sort: StateFlow<SortOrder> = _sort.asStateFlow()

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
            _state.value = backend.history()
            _refreshing.value = false
        }
    }

    fun setSort(order: SortOrder) {
        _sort.value = order
    }

    fun sortedEntries(entries: List<HistoryEntry>): List<HistoryEntry> =
        TrackSorting.sortBy(entries, _sort.value) { it.track }

    /** "2 hours ago", against the clock this ViewModel was built with. */
    fun playedAgo(entry: HistoryEntry): String = RelativeTime.of(clock(), entry.playedAtEpochSecond)
}
