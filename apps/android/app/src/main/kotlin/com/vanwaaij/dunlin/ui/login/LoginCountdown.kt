package com.vanwaaij.dunlin.ui.login

/**
 * The "expires in 4:32" line under the device code, and the TalkBack wording for it.
 *
 * Pure and separate from the screen because it is read out loud: "4:32" is a clock to a
 * sighted user and nonsense to a screen reader, so there are two renderings of the same
 * number and both are tested.
 */
object LoginCountdown {

    /** The tick the screen redraws on. One second, because the display has second resolution. */
    const val TICK_MS = 1_000L

    /** `m:ss`, clamped at zero — a negative countdown is a bug the user should never see. */
    fun clock(remainingMs: Long): String {
        val seconds = (remainingMs.coerceAtLeast(0) + 999) / 1_000
        return "${seconds / 60}:${(seconds % 60).toString().padStart(2, '0')}"
    }

    /** What TalkBack says instead of the clock. */
    fun spoken(remainingMs: Long): String {
        val seconds = (remainingMs.coerceAtLeast(0) + 999) / 1_000
        val minutes = seconds / 60
        return when {
            seconds == 0L -> "This code has expired"
            minutes == 0L -> "This code expires in $seconds seconds"
            minutes == 1L -> "This code expires in 1 minute ${seconds % 60} seconds"
            else -> "This code expires in $minutes minutes ${seconds % 60} seconds"
        }
    }

    /**
     * A device code is read out and typed on another device, so TalkBack has to say it
     * character by character — "D, U, N, L, one, N", not "dunlin". Commas are what the
     * TalkBack engine pauses on.
     */
    fun spelled(code: String): String = code.map { character ->
        if (character.isDigit()) character.toString() else character.uppercaseChar().toString()
    }.joinToString(", ")
}
