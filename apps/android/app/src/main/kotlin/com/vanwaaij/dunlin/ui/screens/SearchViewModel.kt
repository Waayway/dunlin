package com.vanwaaij.dunlin.ui.screens

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.vanwaaij.dunlin.backend.Backend
import com.vanwaaij.dunlin.backend.BackendResult
import com.vanwaaij.dunlin.domain.SearchResults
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

    fun onQueryChange(value: String) {
        _query.value = value
        if (value.isBlank()) {
            _state.value = BackendResult.Ok(SearchResults(value))
            return
        }
        search()
    }

    fun search() {
        val value = _query.value
        if (value.isBlank()) return
        _state.value = BackendResult.Loading
        viewModelScope.launch { _state.value = backend.search(value) }
    }
}
