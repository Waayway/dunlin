package com.vanwaaij.dunlin.ui.screens

import androidx.lifecycle.ViewModel
import com.vanwaaij.dunlin.backend.BackendChoice
import com.vanwaaij.dunlin.di.Settings
import com.vanwaaij.dunlin.di.SettingsStore
import com.vanwaaij.dunlin.domain.Quality
import com.vanwaaij.dunlin.ui.theme.ThemeChoice
import kotlinx.coroutines.flow.StateFlow

/**
 * Settings. The store pushes the change to the backend's AI filter (see
 * [com.vanwaaij.dunlin.di.AppContainer]), so flipping the switch re-filters Home and the
 * queue without the screen knowing about the backend.
 */
class SettingsViewModel(private val store: SettingsStore) : ViewModel() {

    val state: StateFlow<Settings> = store.state

    fun setAllowAiTracks(allow: Boolean) = store.setAllowAiTracks(allow)

    fun setQuality(quality: Quality) = store.setQuality(quality)

    fun setTheme(theme: ThemeChoice) = store.setTheme(theme)

    fun setShowFrameStats(show: Boolean) = store.setShowFrameStats(show)

    fun setBackend(choice: BackendChoice) = store.setBackendChoice(choice)
}
