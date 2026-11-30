package com.vanwaaij.dunlin.domain

/** Stream quality, mirroring the tiers `app-core` exposes. */
enum class Quality(val label: String) {
    Low("LOW"),
    High("HIGH"),
    Lossless("FLAC"),
    HiRes("MAX"),
    ;

    /** True for the tiers the quality pill highlights. */
    val isHiFi: Boolean get() = this == Lossless || this == HiRes
}
