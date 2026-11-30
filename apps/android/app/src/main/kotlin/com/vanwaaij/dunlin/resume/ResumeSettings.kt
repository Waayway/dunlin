package com.vanwaaij.dunlin.resume

/** The "What to resume" choice from Settings > Android Auto and car. */
enum class ResumeChoice(val label: String) {
    WhereILeftOff("Resume where I left off"),
    ContextFromStart("Last playlist or album from its beginning"),
    ChosenPlaylist("A playlist I choose"),
    ShuffleFavorites("Shuffle my favourites"),
    RadioFromLastTrack("Radio from the last track"),
}

/**
 * The owner's answers to "what should happen when something asks me to resume". Kept
 * apart from [com.vanwaaij.dunlin.di.Settings] so [ResumePolicy] stays a pure function of
 * values and has no Android or SharedPreferences dependency.
 */
data class ResumeSettings(
    val choice: ResumeChoice = ResumeChoice.WhereILeftOff,
    /** The playlist id for [ResumeChoice.ChosenPlaylist]; blank until one is picked. */
    val playlistId: String = "",
    /** 0 = no limit; otherwise only resume if the last listen was within this many hours. */
    val withinHours: Int = 0,
    /** 0, 2 or 5 seconds of fade-in applied when a resume request starts playback. */
    val fadeSeconds: Int = 0,
) {
    companion object {
        /** The rows the settings screen offers for "only if I listened within". */
        val windowOptions: List<Int> = listOf(0, 1, 3, 12, 24)

        /** The rows the settings screen offers for the fade-in. */
        val fadeOptions: List<Int> = listOf(0, 2, 5)

        fun windowLabel(hours: Int): String = if (hours == 0) "Off" else "${hours}h"

        fun fadeLabel(seconds: Int): String = if (seconds == 0) "Off" else "${seconds}s"
    }
}
