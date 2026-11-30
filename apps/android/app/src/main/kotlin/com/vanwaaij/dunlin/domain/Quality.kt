package com.vanwaaij.dunlin.domain

/**
 * Stream quality, mirroring the tiers `app-core` exposes. The constant names are the Rust
 * core's (`dunlin_core::dto::Quality`); [label] is what the pill shows and is unchanged.
 */
enum class Quality(val label: String) {
    Normal("LOW"),
    High("HIGH"),
    Lossless("FLAC"),
    HiRes("MAX"),
    ;

    /** True for the tiers the quality pill highlights. */
    val isHiFi: Boolean get() = this == Lossless || this == HiRes
}
