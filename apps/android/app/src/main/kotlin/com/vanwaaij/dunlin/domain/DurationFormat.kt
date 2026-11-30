package com.vanwaaij.dunlin.domain

/** Track and list durations, formatted the same way everywhere. */
object DurationFormat {

    /** "4:07", and "1:02:33" once it passes an hour. */
    fun clock(ms: Long): String {
        val total = (ms.coerceAtLeast(0) + 500) / 1000
        val hours = total / 3600
        val minutes = (total % 3600) / 60
        val seconds = total % 60
        return if (hours > 0) "%d:%02d:%02d".format(hours, minutes, seconds)
        else "%d:%02d".format(minutes, seconds)
    }

    /** "52 min" / "1 h 14 min", for album and playlist headers. */
    fun coarse(ms: Long): String {
        val minutes = (ms.coerceAtLeast(0) / 60_000).toInt()
        return if (minutes < 60) "$minutes min" else "${minutes / 60} h ${minutes % 60} min"
    }
}
