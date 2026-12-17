package com.vanwaaij.dunlin.domain

/**
 * How far ahead of the speaker the current and next track are kept fetched (D17/phase
 * 22a). The constant names are the shared Rust core's (`dunlin_core::dto::BufferAhead`).
 */
enum class BufferAhead(val label: String) {
    Standard("Standard"),
    Long("Long"),
}
