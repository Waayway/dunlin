package com.vanwaaij.dunlin.di

import android.content.SharedPreferences
import com.vanwaaij.dunlin.domain.Quality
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

    fun setTheme(theme: ThemeChoice) = write(current.copy(theme = theme))

    fun setShowFrameStats(show: Boolean) = write(current.copy(showFrameStats = show))

    private fun write(settings: Settings) {
        prefs.edit()
            .putBoolean(KEY_ALLOW_AI, settings.allowAiTracks)
            .putString(KEY_QUALITY, settings.quality.name)
            .putString(KEY_THEME, settings.theme.name)
            .putBoolean(KEY_FRAME_STATS, settings.showFrameStats)
            .apply()
        _state.value = settings
    }

    private fun read(): Settings {
        val defaults = Settings()
        return Settings(
            allowAiTracks = prefs.getBoolean(KEY_ALLOW_AI, defaults.allowAiTracks),
            quality = prefs.getString(KEY_QUALITY, null)
                ?.let { name -> Quality.entries.firstOrNull { it.name == name } }
                ?: defaults.quality,
            theme = prefs.getString(KEY_THEME, null)
                ?.let { name -> ThemeChoice.entries.firstOrNull { it.name == name } }
                ?: defaults.theme,
            showFrameStats = prefs.getBoolean(KEY_FRAME_STATS, defaults.showFrameStats),
        )
    }

    private companion object {
        const val KEY_ALLOW_AI = "allow_ai_tracks"
        const val KEY_QUALITY = "quality"
        const val KEY_THEME = "theme"
        const val KEY_FRAME_STATS = "show_frame_stats"
    }
}
