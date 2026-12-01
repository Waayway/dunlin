package com.vanwaaij.dunlin.ui.favorites

/**
 * What a heart may say. Three states and not a `Boolean`, because the two-state heart is
 * the bug: before the favourite id set has loaded — or when its load failed — a hollow
 * heart claims "you have not liked this", which is a thing the app does not know.
 */
enum class HeartState {
    Liked,
    NotLiked,

    /** Nobody has asked TIDAL yet, or asking failed. Drawn as a muted outline. */
    Unknown,
}
