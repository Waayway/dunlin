package com.vanwaaij.dunlin.di

import android.content.SharedPreferences
import com.vanwaaij.dunlin.backend.BackendChoice
import com.vanwaaij.dunlin.backend.FakeOutput
import com.vanwaaij.dunlin.backend.LoginScenario
import com.vanwaaij.dunlin.domain.AudioCacheLimit
import com.vanwaaij.dunlin.domain.AudioCacheSettings
import com.vanwaaij.dunlin.domain.BufferAhead
import com.vanwaaij.dunlin.domain.Quality
import com.vanwaaij.dunlin.resume.ResumeChoice
import com.vanwaaij.dunlin.resume.ResumeSettings
import com.vanwaaij.dunlin.ui.theme.ThemeChoice
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

/**
 * Settings on top of [SharedPreferences], exposed as a [StateFlow] so the theme and the AI
 * switch recompose the whole app. Phase 8 replaces the storage with the shared Rust store;
 * the [StateFlow] surface stays.
 */
class SettingsStore(private val prefs: SharedPreferences) {

    private val _state = MutableStateFlow(read())

    val state: StateFlow<Settings> = _state.asStateFlow()

    val current: Settings get() = _state.value

    fun setAllowAiTracks(allow: Boolean) = write(current.copy(allowAiTracks = allow))

    fun setQuality(quality: Quality) = write(current.copy(quality = quality))

    /** [AppContainer] collects it and pushes it into the backend (D17/phase 22a). */
    fun setBufferAhead(ahead: BufferAhead) = write(current.copy(bufferAhead = ahead))

    /** [AppContainer] collects it and pushes it into the backend (phase 25/D18). */
    fun setAutoplay(enabled: Boolean) = write(current.copy(autoplay = enabled))

    /** [AppContainer] collects it and pushes it into the backend (D17/phase 22b). */
    fun setAudioCacheEnabled(enabled: Boolean) =
        write(current.copy(audioCache = current.audioCache.copy(enabled = enabled)))

    /** [AppContainer] collects it and pushes it into the backend (D17/phase 22b). */
    fun setAudioCacheLimit(limit: AudioCacheLimit) =
        write(current.copy(audioCache = current.audioCache.copy(limit = limit)))

    /** [AppContainer] collects it and pushes it into the backend (F-24). */
    fun setCrossfadeSecs(secs: Int) = write(current.copy(crossfadeSecs = secs.coerceIn(0, 12)))

    fun setTheme(theme: ThemeChoice) = write(current.copy(theme = theme))

    fun setShowFrameStats(show: Boolean) = write(current.copy(showFrameStats = show))

    /** The app's own "Reduce motion"; see [Settings.reduceMotion]. */
    fun setReduceMotion(reduce: Boolean) = write(current.copy(reduceMotion = reduce))

    /**
     * Debug builds only (see [com.vanwaaij.dunlin.perf.showDeveloperTools]). Takes effect
     * on the next app start: the backend is built once per process and swapping it under a
     * running player would leave the media session pointing at a dead transport.
     */
    fun setBackendChoice(choice: BackendChoice) = write(current.copy(backend = choice))

    /** Debug builds only; [AppContainer] pushes it into the Kotlin fake immediately. */
    fun setLoginScenario(scenario: LoginScenario) = write(current.copy(loginScenario = scenario))

    /** Debug builds only; [AppContainer] pushes it into the Kotlin fake immediately. */
    fun setFakeOutput(output: FakeOutput) = write(current.copy(fakeOutput = output))

    fun setResumeChoice(choice: ResumeChoice) = write(current.copy(resume = current.resume.copy(choice = choice)))

    fun setResumePlaylistId(id: String) = write(current.copy(resume = current.resume.copy(playlistId = id)))

    fun setResumeWithinHours(hours: Int) = write(current.copy(resume = current.resume.copy(withinHours = hours)))

    fun setResumeFadeSeconds(seconds: Int) = write(current.copy(resume = current.resume.copy(fadeSeconds = seconds)))

    /** Remembers that the notification permission was refused; never un-set by the app. */
    fun setNotificationDenied(denied: Boolean) = write(current.copy(notificationDenied = denied))

    private fun write(settings: Settings) {
        prefs.edit()
            .putBoolean(KEY_ALLOW_AI, settings.allowAiTracks)
            .putString(KEY_QUALITY, settings.quality.name)
            .putString(KEY_BUFFER_AHEAD, settings.bufferAhead.name)
            .putBoolean(KEY_AUTOPLAY, settings.autoplay)
            .putBoolean(KEY_AUDIO_CACHE_ENABLED, settings.audioCache.enabled)
            .putString(KEY_AUDIO_CACHE_LIMIT, settings.audioCache.limit.name)
            .putInt(KEY_CROSSFADE_SECS, settings.crossfadeSecs)
            .putString(KEY_THEME, settings.theme.name)
            .putBoolean(KEY_FRAME_STATS, settings.showFrameStats)
            .putBoolean(KEY_REDUCE_MOTION, settings.reduceMotion)
            .putString(KEY_BACKEND, settings.backend.id)
            .putString(KEY_LOGIN_SCENARIO, settings.loginScenario.id)
            .putString(KEY_FAKE_OUTPUT, settings.fakeOutput.id)
            .putString(KEY_RESUME_CHOICE, settings.resume.choice.name)
            .putString(KEY_RESUME_PLAYLIST, settings.resume.playlistId)
            .putInt(KEY_RESUME_WINDOW, settings.resume.withinHours)
            .putInt(KEY_RESUME_FADE, settings.resume.fadeSeconds)
            .putBoolean(KEY_NOTIFICATION_DENIED, settings.notificationDenied)
            .apply()
        _state.value = settings
    }

    private fun legacyQuality(name: String): Quality? = if (name == "Low") Quality.Normal else null

    private fun read(): Settings {
        val defaults = Settings()
        return Settings(
            allowAiTracks = prefs.getBoolean(KEY_ALLOW_AI, defaults.allowAiTracks),
            // "Low" is the pre-9e name of Quality.Normal. It is read, never written: an
            // install that already stored it must not silently fall back to the default.
            quality = prefs.getString(KEY_QUALITY, null)
                ?.let { name -> Quality.entries.firstOrNull { it.name == name } ?: legacyQuality(name) }
                ?: defaults.quality,
            bufferAhead = prefs.getString(KEY_BUFFER_AHEAD, null)
                ?.let { name -> BufferAhead.entries.firstOrNull { it.name == name } }
                ?: defaults.bufferAhead,
            autoplay = prefs.getBoolean(KEY_AUTOPLAY, defaults.autoplay),
            audioCache = AudioCacheSettings(
                enabled = prefs.getBoolean(KEY_AUDIO_CACHE_ENABLED, defaults.audioCache.enabled),
                limit = prefs.getString(KEY_AUDIO_CACHE_LIMIT, null)
                    ?.let { name -> AudioCacheLimit.entries.firstOrNull { it.name == name } }
                    ?: defaults.audioCache.limit,
            ),
            crossfadeSecs = prefs.getInt(KEY_CROSSFADE_SECS, defaults.crossfadeSecs),
            theme = prefs.getString(KEY_THEME, null)
                ?.let { name -> ThemeChoice.entries.firstOrNull { it.name == name } }
                ?: defaults.theme,
            showFrameStats = prefs.getBoolean(KEY_FRAME_STATS, defaults.showFrameStats),
            reduceMotion = prefs.getBoolean(KEY_REDUCE_MOTION, defaults.reduceMotion),
            backend = BackendChoice.of(prefs.getString(KEY_BACKEND, null) ?: defaults.backend.id),
            loginScenario = LoginScenario.of(
                prefs.getString(KEY_LOGIN_SCENARIO, null) ?: defaults.loginScenario.id,
            ),
            fakeOutput = FakeOutput.of(prefs.getString(KEY_FAKE_OUTPUT, null) ?: defaults.fakeOutput.id),
            resume = ResumeSettings(
                choice = prefs.getString(KEY_RESUME_CHOICE, null)
                    ?.let { name -> ResumeChoice.entries.firstOrNull { it.name == name } }
                    ?: defaults.resume.choice,
                playlistId = prefs.getString(KEY_RESUME_PLAYLIST, null) ?: defaults.resume.playlistId,
                withinHours = prefs.getInt(KEY_RESUME_WINDOW, defaults.resume.withinHours),
                fadeSeconds = prefs.getInt(KEY_RESUME_FADE, defaults.resume.fadeSeconds),
            ),
            notificationDenied = prefs.getBoolean(KEY_NOTIFICATION_DENIED, defaults.notificationDenied),
        )
    }

    private companion object {
        const val KEY_ALLOW_AI = "allow_ai_tracks"
        const val KEY_QUALITY = "quality"
        const val KEY_BUFFER_AHEAD = "buffer_ahead"
        const val KEY_AUTOPLAY = "autoplay"
        const val KEY_AUDIO_CACHE_ENABLED = "audio_cache_enabled"
        const val KEY_AUDIO_CACHE_LIMIT = "audio_cache_limit"
        const val KEY_CROSSFADE_SECS = "crossfade_secs"
        const val KEY_THEME = "theme"
        const val KEY_FRAME_STATS = "show_frame_stats"
        const val KEY_REDUCE_MOTION = "reduce_motion"
        const val KEY_BACKEND = "backend_choice"
        const val KEY_LOGIN_SCENARIO = "login_scenario"
        const val KEY_FAKE_OUTPUT = "fake_output"
        const val KEY_RESUME_CHOICE = "resume_choice"
        const val KEY_RESUME_PLAYLIST = "resume_playlist_id"
        const val KEY_RESUME_WINDOW = "resume_within_hours"
        const val KEY_RESUME_FADE = "resume_fade_seconds"
        const val KEY_NOTIFICATION_DENIED = "notification_permission_denied"
    }
}
