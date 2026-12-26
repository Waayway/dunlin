package com.vanwaaij.dunlin.domain

/** "2 hours ago" for a history row, the same bands the desktop's history page uses. */
object RelativeTime {

    /**
     * "just now" / "14 minutes ago" / "3 hours ago" / "yesterday" / "6 days ago" /
     * "3 weeks ago". Coarse on purpose: the exact second a track was played is noise.
     *
     * A `playedAtEpochSecond` in the future (a clock that moved backwards) reads as
     * "just now" rather than as a negative age.
     */
    fun of(nowEpochSecond: Long, playedAtEpochSecond: Long): String {
        val seconds = (nowEpochSecond - playedAtEpochSecond).coerceAtLeast(0)
        val minutes = seconds / 60
        val hours = minutes / 60
        val days = hours / 24
        return when {
            minutes == 0L -> "just now"
            minutes == 1L -> "1 minute ago"
            hours == 0L -> "$minutes minutes ago"
            hours == 1L -> "1 hour ago"
            days == 0L -> "$hours hours ago"
            days == 1L -> "yesterday"
            days < 14 -> "$days days ago"
            else -> "${days / 7} weeks ago"
        }
    }
}
