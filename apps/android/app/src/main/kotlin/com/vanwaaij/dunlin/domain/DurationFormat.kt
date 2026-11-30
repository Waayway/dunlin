package com.vanwaaij.dunlin.domain

/** Track and list durations, formatted the same way everywhere. */
object DurationFormat {

    /**
     * "4:07", and "1:02:33" once it passes an hour.
     *
     * Built by hand rather than with `String.format`: this runs once per visible track row
     * and once per frame in the player's time labels, and a `Formatter` plus boxed
     * arguments on that path is pure waste.
     */
    fun clock(ms: Long): String {
        val total = (ms.coerceAtLeast(0) + 500) / 1000
        val hours = total / 3600
        val minutes = (total % 3600) / 60
        val seconds = total % 60
        return if (hours > 0) {
            "$hours:${pad(minutes)}:${pad(seconds)}"
        } else {
            "$minutes:${pad(seconds)}"
        }
    }

    private fun pad(value: Long): String = if (value < 10) "0$value" else value.toString()

    /** "52 min" / "1 h 14 min", for album and playlist headers. */
    fun coarse(ms: Long): String {
        val minutes = (ms.coerceAtLeast(0) / 60_000).toInt()
        return if (minutes < 60) "$minutes min" else "${minutes / 60} h ${minutes % 60} min"
    }
}
