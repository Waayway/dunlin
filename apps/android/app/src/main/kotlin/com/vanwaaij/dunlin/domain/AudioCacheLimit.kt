package com.vanwaaij.dunlin.domain

/**
 * How much disk the local track cache (D17/phase 22b) may use. The constant names are
 * the shared Rust core's (`dunlin_core::dto::AudioCacheLimit`).
 */
enum class AudioCacheLimit(val label: String) {
    OneGb("1 GB"),
    FiveGb("5 GB"),
    TenGb("10 GB"),
    TwentyGb("20 GB"),
}
