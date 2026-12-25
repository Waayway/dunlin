package com.vanwaaij.dunlin.ui.screens

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.vanwaaij.dunlin.backend.BackendChoice
import com.vanwaaij.dunlin.backend.FakeOutput
import com.vanwaaij.dunlin.backend.LoginScenario
import com.vanwaaij.dunlin.di.Settings
import com.vanwaaij.dunlin.di.SettingsStore
import com.vanwaaij.dunlin.domain.AudioCacheLimit
import com.vanwaaij.dunlin.domain.BufferAhead
import com.vanwaaij.dunlin.domain.Quality
import com.vanwaaij.dunlin.ui.theme.ThemeChoice
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch

/**
 * Settings. The store pushes the change to the backend's AI filter (see
 * [com.vanwaaij.dunlin.di.AppContainer]), so flipping the switch re-filters Home and the
 * queue without the screen knowing about the backend.
 */
class SettingsViewModel(
    private val store: SettingsStore,
    /** [com.vanwaaij.dunlin.di.AppContainer.applyLoginScenario]; a no-op off the fake. */
    private val applyLoginScenario: suspend (LoginScenario) -> Unit = {},
    /** Asks the one session gate to re-read the backend after the scenario changed it. */
    private val onSessionReset: () -> Unit = {},
) : ViewModel() {

    val state: StateFlow<Settings> = store.state

    fun setAllowAiTracks(allow: Boolean) = store.setAllowAiTracks(allow)

    fun setQuality(quality: Quality) = store.setQuality(quality)

    /**
     * Settings > Read-ahead. Only the store is written: [com.vanwaaij.dunlin.di.AppContainer]
     * collects it and pushes it into the backend, the same reasoning the AI filter uses.
     */
    fun setBufferAhead(ahead: BufferAhead) = store.setBufferAhead(ahead)

    /**
     * Settings > Autoplay. Only the store is written: [com.vanwaaij.dunlin.di.AppContainer]
     * collects it and pushes it into the backend, the same reasoning read-ahead uses.
     */
    fun setAutoplay(enabled: Boolean) = store.setAutoplay(enabled)

    /**
     * Settings > "Keep played tracks". Only the store is written:
     * [com.vanwaaij.dunlin.di.AppContainer] collects it and pushes it into the backend,
     * the same reasoning read-ahead uses.
     */
    fun setAudioCacheEnabled(enabled: Boolean) = store.setAudioCacheEnabled(enabled)

    fun setAudioCacheLimit(limit: AudioCacheLimit) = store.setAudioCacheLimit(limit)

    fun setTheme(theme: ThemeChoice) = store.setTheme(theme)

    fun setShowFrameStats(show: Boolean) = store.setShowFrameStats(show)

    fun setReduceMotion(reduce: Boolean) = store.setReduceMotion(reduce)

    fun setBackend(choice: BackendChoice) = store.setBackendChoice(choice)

    /**
     * Persist, reset the fake's session, *then* tell the gate — in that order, because the
     * gate reading the session before it was reset is how the screen would show the old
     * state and look broken.
     */
    fun setLoginScenario(scenario: LoginScenario) {
        store.setLoginScenario(scenario)
        viewModelScope.launch {
            applyLoginScenario(scenario)
            onSessionReset()
        }
    }

    /**
     * Settings > Developer > Pretend output. Only the store is written: [AppContainer]
     * collects it and pushes it into the Kotlin fake, so there is one writer of that live
     * state rather than two racing (the same reasoning the backend switch uses).
     */
    fun setFakeOutput(output: FakeOutput) = store.setFakeOutput(output)
}
