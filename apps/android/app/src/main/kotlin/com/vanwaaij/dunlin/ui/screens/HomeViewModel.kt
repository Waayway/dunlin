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
            _state.value = backend.home()
            _refreshing.value = false
        }
    }
}
