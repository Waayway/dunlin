package com.vanwaaij.dunlin.ui.screens

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.vanwaaij.dunlin.backend.Backend
import com.vanwaaij.dunlin.backend.BackendResult
import com.vanwaaij.dunlin.domain.SearchResults
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch

/**
 * Search. An empty query resets to [BackendResult.Ok] with an empty [SearchResults], which
 * is what makes the screen show its "type to search" state rather than a spinner.
 */
class SearchViewModel(private val backend: Backend) : ViewModel() {

    private val _query = MutableStateFlow("")
    val query: StateFlow<String> = _query.asStateFlow()

    private val _state = MutableStateFlow<BackendResult<SearchResults>>(BackendResult.Ok(SearchResults("")))
    val state: StateFlow<BackendResult<SearchResults>> = _state.asStateFlow()

    private var searchJob: Job? = null

    fun onQueryChange(value: String) {
        _query.value = value
        if (value.isBlank()) {
            searchJob?.cancel()
            _state.value = BackendResult.Ok(SearchResults(value))
            return
        }
        search()
    }

    /**
     * Debounces ~250 ms after the last keystroke (D-9, the same wait the desktop's
     * `trigger_search` uses) and cancels whatever search was still in flight, so a slow
     * reply to an older query can never land after a newer one's. The results already on
     * screen stay there the whole time -- there is no `Loading` in between, unlike a
     * first load, so the list does not flash a skeleton on every keystroke.
     */
    fun search() {
        val value = _query.value
        if (value.isBlank()) return
        searchJob?.cancel()
        searchJob = viewModelScope.launch {
            delay(DEBOUNCE_MS)
            _state.value = backend.search(value)
        }
    }

    private companion object {
        const val DEBOUNCE_MS = 250L
    }
}
