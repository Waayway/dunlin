package com.vanwaaij.dunlin.ui.screens

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.vanwaaij.dunlin.backend.Backend
import com.vanwaaij.dunlin.backend.valueOrNull
import com.vanwaaij.dunlin.di.CarDeps
import com.vanwaaij.dunlin.di.SettingsStore
import com.vanwaaij.dunlin.domain.Playlist
import com.vanwaaij.dunlin.domain.isSignedIn
import com.vanwaaij.dunlin.resume.ResumeChoice
import com.vanwaaij.dunlin.resume.ResumeLogEntry
import com.vanwaaij.dunlin.resume.ResumeSession
import com.vanwaaij.dunlin.resume.ResumeSettings
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch

/** What Settings > Android Auto and car shows. */
data class CarSettingsState(
    val resume: ResumeSettings = ResumeSettings(),
    /** Null means "nothing stored"; the screen says so in as many words. */
    val stored: ResumeSession? = null,
    val storedAgeMs: Long = 0,
    val log: List<ResumeLogEntry> = emptyList(),
    /** For the "A playlist I choose" picker. */
    val playlists: List<Playlist> = emptyList(),
    /** False makes the "Will resume" line say to sign in; nothing can be played without one. */
    val signedIn: Boolean = true,
)

/**
 * The "Android Auto and car" screen's state: the "What to resume" settings, what is
 * actually stored right now (so the owner can see that it remembered *before* he drives),
 * and the last twenty resume decisions.
 */
class CarSettingsViewModel(
    private val store: SettingsStore,
    private val car: CarDeps,
    private val backend: Backend,
    private val clock: () -> Long = System::currentTimeMillis,
) : ViewModel() {

    private val stored = MutableStateFlow<Pair<ResumeSession?, Long>>(null to 0L)

    private val _state = MutableStateFlow(
        CarSettingsState(resume = store.current.resume, signedIn = backend.loginStatus().isSignedIn),
    )

    val state: StateFlow<CarSettingsState> = _state.asStateFlow()

    init {
        viewModelScope.launch { car.resumeLog.load() }
        viewModelScope.launch {
            store.state.collect { settings -> _state.value = _state.value.copy(resume = settings.resume) }
        }
        viewModelScope.launch {
            car.resumeLog.entries.collect { entries -> _state.value = _state.value.copy(log = entries) }
        }
        viewModelScope.launch {
            stored.collect { (session, age) ->
                _state.value = _state.value.copy(stored = session, storedAgeMs = age)
            }
        }
        viewModelScope.launch {
            val playlists = backend.library().valueOrNull()?.playlists.orEmpty()
            _state.value = _state.value.copy(playlists = playlists)
        }
        refreshStored()
    }

    /** Re-reads the resume store; cheap (one small file) and always off the main thread. */
    fun refreshStored() {
        viewModelScope.launch {
            val session = car.controller.storedSession()
            stored.value = session to (session?.let { clock() - it.lastPlayedAtEpochMs } ?: 0L)
            // Re-read on the same pass: a sign-out happens while this screen is in the back
            // stack, and the line it drives would otherwise still promise a resume.
            _state.value = _state.value.copy(signedIn = backend.loginStatus().isSignedIn)
        }
    }

    fun setChoice(choice: ResumeChoice) = store.setResumeChoice(choice)

    fun setPlaylistId(id: String) = store.setResumePlaylistId(id)

    fun setWithinHours(hours: Int) = store.setResumeWithinHours(hours)

    fun setFadeSeconds(seconds: Int) = store.setResumeFadeSeconds(seconds)

    /** "Clear listening state": the only thing besides logout that empties the store. */
    fun clearStoredSession() {
        viewModelScope.launch {
            car.controller.clearStoredSession()
            refreshStored()
        }
    }
}
