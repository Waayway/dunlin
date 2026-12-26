package com.vanwaaij.dunlin.domain

/** "1 track" / "2 tracks" -- a count every album and playlist subtitle shows (D-44). */
fun trackCountLabel(count: Int): String = if (count == 1) "1 track" else "$count tracks"
