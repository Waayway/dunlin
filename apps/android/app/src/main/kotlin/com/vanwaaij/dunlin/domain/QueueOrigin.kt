package com.vanwaaij.dunlin.domain

/**
 * Where one queue entry came from (phase 25/D18 autoplay) — what the queue page's
 * "Recommended" sub-heading keys off (F-17). The constant names are the shared Rust
 * core's (`dunlin_core::dto::QueueOrigin`).
 */
enum class QueueOrigin { Context, User, Autoplay }
