package com.vanwaaij.dunlin.ui.screens

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.vanwaaij.dunlin.backend.BackendChoice
import com.vanwaaij.dunlin.backend.FakeOutput
import com.vanwaaij.dunlin.backend.LoginScenario
import com.vanwaaij.dunlin.di.Diagnostics
import com.vanwaaij.dunlin.di.Settings
import com.vanwaaij.dunlin.di.SettingsStore
import com.vanwaaij.dunlin.domain.AudioCacheLimit
import com.vanwaaij.dunlin.domain.AudioCacheUsage
import com.vanwaaij.dunlin.domain.BufferAhead
import com.vanwaaij.dunlin.domain.Quality
import com.vanwaaij.dunlin.ui.theme.ThemeChoice
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.flowOn
import kotlinx.coroutines.flow.stateIn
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
    /**
     * [com.vanwaaij.dunlin.di.AppContainer.diagnosticsNow]: synchronous FFI reads, a
     * notification-access read and a `PowerManager` binder call (F-11). Read on
     * [Dispatchers.IO] by [diagnostics], never from the composable body.
     */
    private val diagnosticsNow: () -> Diagnostics = { Diagnostics.of(BackendChoice.DEFAULT, BackendChoice.DEFAULT) },
    /** `Backend.audioCacheUsage`; the same off-composition reasoning as [diagnosticsNow]. */
    private val audioCacheUsageNow: () -> AudioCacheUsage = { AudioCacheUsage() },
    /** Overridden in tests so polling does not need to wait on real wall-clock time. */
    private val ioDispatcher: CoroutineDispatcher = Dispatchers.IO,
) : ViewModel() {

    val state: StateFlow<Settings> = store.state

    /**
     * Refreshed on entry and every [REFRESH_MS] while the Settings screen is visible,
     * computed on [Dispatchers.IO] — F-11: this used to be a blocking call straight from
     * the composable body, on every recomposition. `WhileSubscribed` starts a fresh poll
     * the moment the screen (re)subscribes and stops it after [STOP_TIMEOUT_MS] with no
     * collector, so a backgrounded screen does not keep reading Diagnostics in a loop.
     */
    val diagnostics: StateFlow<Diagnostics> = pollingFlow(REFRESH_MS, ioDispatcher, diagnosticsNow).stateIn(
        viewModelScope,
        SharingStarted.WhileSubscribed(STOP_TIMEOUT_MS),
        // Not `diagnosticsNow()`: the seed has to be free, since `stateIn` evaluates it
        // right here on whichever thread built this ViewModel — the same main thread F-11
        // is about keeping off blocking reads. The real value arrives within REFRESH_MS of
        // the first collector.
        Diagnostics.of(BackendChoice.DEFAULT, BackendChoice.DEFAULT),
    )

    /** The Storage row's own number, refreshed the same way as [diagnostics]. */
    val audioCacheUsage: StateFlow<AudioCacheUsage> = pollingFlow(REFRESH_MS, ioDispatcher, audioCacheUsageNow)
        .stateIn(viewModelScope, SharingStarted.WhileSubscribed(STOP_TIMEOUT_MS), AudioCacheUsage())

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

    /**
     * Settings > Crossfade (F-24). Only the store is written: [com.vanwaaij.dunlin.di.AppContainer]
     * collects it and pushes it into the backend, the same reasoning read-ahead uses.
     */
    fun setCrossfadeSecs(secs: Int) = store.setCrossfadeSecs(secs)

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

    private companion object {
        const val REFRESH_MS = 3_000L
        const val STOP_TIMEOUT_MS = 5_000L
    }
}

/**
 * `read`, then `read` again every [intervalMs], switched onto [dispatcher] — F-11's whole
 * fix: a value that used to be read inline from the composable body (a blocking FFI call
 * on every recomposition) becomes a value read on a background dispatcher, on a schedule,
 * regardless of how often the screen recomposes.
 *
 * A top-level function and not a method on [SettingsViewModel] so it is reachable from a
 * test with no [SettingsStore] (and so no [android.content.SharedPreferences]) at all.
 */
internal fun <T> pollingFlow(intervalMs: Long, dispatcher: CoroutineDispatcher, read: () -> T): Flow<T> = flow {
    while (true) {
        emit(read())
        delay(intervalMs)
    }
}.flowOn(dispatcher)
