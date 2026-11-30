package com.vanwaaij.dunlin.domain

/**
 * Shuffle v2 from the desktop plan (phase 7c): plain shuffle never repeats a track until
 * the list is exhausted, and the two "keep runs" modes hold albums or artists together.
 */
enum class ShuffleMode(val label: String) {
    Off("Off"),
    On("Shuffle"),
    KeepAlbumRuns("Keep album runs"),
    KeepArtistRuns("Keep artist runs"),
}

enum class RepeatMode(val label: String) {
    Off("Off"),
    All("Repeat all"),
    One("Repeat one"),
}
