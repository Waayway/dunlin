package com.vanwaaij.dunlin.ui.screens

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.vanwaaij.dunlin.backend.Backend
import com.vanwaaij.dunlin.backend.BackendResult
import com.vanwaaij.dunlin.domain.HomeFeed
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch

/**
 * Home's state. Like every ViewModel here it holds a [BackendResult], so the screen renders
 * loading, error and empty from one value and never sees a half-filled state object.
 */
class HomeViewModel(private val backend: Backend) : ViewModel() {

    private val _state = MutableStateFlow<BackendResult<HomeFeed>>(BackendResult.Loading)
    val state: StateFlow<BackendResult<HomeFeed>> = _state.asStateFlow()

    init {
        load()
    }

    fun load() {
        _state.value = BackendResult.Loading
        viewModelScope.launch { _state.value = backend.home() }
    }
}
