package com.vanwaaij.dunlin.domain

/**
 * Stream quality, mirroring the tiers `app-core` exposes. The constant names, and
 * [label] (F-12), are the Rust core's own (`dunlin_core::dto::Quality`,
 * `app_core::Quality::badge_label`) — the codec-truthful words the desktop pill shows,
 * not a separate Android wording.
 */
enum class Quality(val label: String) {
    Normal("AAC"),
    High("AAC+"),
    Lossless("FLAC"),
    HiRes("HI-RES"),
    ;

    /** True for the tiers the quality pill highlights. */
    val isHiFi: Boolean get() = this == Lossless || this == HiRes
}
