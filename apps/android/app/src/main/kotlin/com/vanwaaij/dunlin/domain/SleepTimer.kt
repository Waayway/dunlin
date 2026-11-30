package com.vanwaaij.dunlin.domain

/**
 * The sleep timer, with exactly the desktop's options (phase 7a): off, five fixed
 * durations, or stop when the current track ends.
 */
sealed interface SleepTimer {
    data object Off : SleepTimer

    data class After(val minutes: Int) : SleepTimer

    data object EndOfTrack : SleepTimer

    companion object {
        /** The menu, in the order the desktop shows it. */
        val options: List<SleepTimer> = listOf(
            Off,
            After(5),
            After(15),
            After(30),
            After(45),
            After(60),
            EndOfTrack,
        )
    }
}

/** The label the sheet and the player menu show. One place, so both agree. */
val SleepTimer.label: String
    get() = when (this) {
        SleepTimer.Off -> "Off"
        is SleepTimer.After -> "$minutes minutes"
        SleepTimer.EndOfTrack -> "End of track"
    }
