package com.vanwaaij.dunlin.images

/**
 * Which set of square sizes TIDAL's resource CDN serves for an image.
 *
 * The distinction is not cosmetic: the CDN serves a *different, non-overlapping* set per
 * kind, and asking for a size that does not exist is a 404 and a blank cover. The desktop
 * hit exactly that in phase 6e with an 80 px playlist cover in the sidebar.
 *
 * The two sets below are not guesses: they are the sizes `app_core::ImageSize::pixels`
 * (`crates/app-core/src/image_id.rs`) can produce, which is every size the Rust core — the
 * thing that builds the URLs this app receives — will ever ask for. Its doc comment lists
 * two more playlist sizes the CDN is believed to serve (480 and 750); they are left out
 * here on purpose, because a size no part of this project has ever requested is a guess,
 * and the cost of guessing is the blank cover this file exists to prevent.
 */
enum class CoverKind {
    /** Album covers, artist pictures, track covers: 80 / 160 / 320 / 640 / 1280. */
    Standard,

    /** Playlist covers: 160 / 320 / 640 / 1080 — no 80 px and no 1280 px variant. */
    Playlist,
}
