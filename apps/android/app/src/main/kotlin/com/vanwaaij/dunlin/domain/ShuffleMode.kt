package com.vanwaaij.dunlin.domain

/**
 * Shuffle v2 from the desktop plan (phase 7c): plain shuffle never repeats a track until
 * the list is exhausted, and the two "runs" modes hold albums or artists together.
 *
 * The constant names are the shared Rust core's (`dunlin_core::dto::ShuffleMode`), so the
 * FFI adapter is a `when` over the same four names and nothing has to be translated twice.
 * The labels are what the UI shows and are unchanged.
 */
enum class ShuffleMode(val label: String) {
    Off("Off"),
    Tracks("Shuffle"),
    AlbumRuns("Keep album runs"),
    ArtistRuns("Keep artist runs"),
}

enum class RepeatMode(val label: String) {
    Off("Off"),
    All("Repeat all"),
    One("Repeat one"),
}
