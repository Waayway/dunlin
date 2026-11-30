package com.vanwaaij.dunlin.di

import android.content.SharedPreferences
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

    fun setTheme(theme: ThemeChoice) = write(current.copy(theme = theme))

    fun setShowFrameStats(show: Boolean) = write(current.copy(showFrameStats = show))

    fun setResumeChoice(choice: ResumeChoice) = write(current.copy(resume = current.resume.copy(choice = choice)))

    fun setResumePlaylistId(id: String) = write(current.copy(resume = current.resume.copy(playlistId = id)))

    fun setResumeWithinHours(hours: Int) = write(current.copy(resume = current.resume.copy(withinHours = hours)))

    fun setResumeFadeSeconds(seconds: Int) = write(current.copy(resume = current.resume.copy(fadeSeconds = seconds)))

    private fun write(settings: Settings) {
        prefs.edit()
            .putBoolean(KEY_ALLOW_AI, settings.allowAiTracks)
            .putString(KEY_QUALITY, settings.quality.name)
            .putString(KEY_THEME, settings.theme.name)
            .putBoolean(KEY_FRAME_STATS, settings.showFrameStats)
            .putString(KEY_RESUME_CHOICE, settings.resume.choice.name)
            .putString(KEY_RESUME_PLAYLIST, settings.resume.playlistId)
            .putInt(KEY_RESUME_WINDOW, settings.resume.withinHours)
            .putInt(KEY_RESUME_FADE, settings.resume.fadeSeconds)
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
            resume = ResumeSettings(
                choice = prefs.getString(KEY_RESUME_CHOICE, null)
                    ?.let { name -> ResumeChoice.entries.firstOrNull { it.name == name } }
                    ?: defaults.resume.choice,
                playlistId = prefs.getString(KEY_RESUME_PLAYLIST, null) ?: defaults.resume.playlistId,
                withinHours = prefs.getInt(KEY_RESUME_WINDOW, defaults.resume.withinHours),
                fadeSeconds = prefs.getInt(KEY_RESUME_FADE, defaults.resume.fadeSeconds),
            ),
        )
    }

    private companion object {
        const val KEY_ALLOW_AI = "allow_ai_tracks"
        const val KEY_QUALITY = "quality"
        const val KEY_THEME = "theme"
        const val KEY_FRAME_STATS = "show_frame_stats"
        const val KEY_RESUME_CHOICE = "resume_choice"
        const val KEY_RESUME_PLAYLIST = "resume_playlist_id"
        const val KEY_RESUME_WINDOW = "resume_within_hours"
        const val KEY_RESUME_FADE = "resume_fade_seconds"
    }
}
