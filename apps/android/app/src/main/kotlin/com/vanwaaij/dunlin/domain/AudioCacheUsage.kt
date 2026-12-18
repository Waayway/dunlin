package com.vanwaaij.dunlin.domain

/**
 * How much the local track cache currently holds (D17/phase 22b), for the Settings row
 * and Diagnostics. All zero on a backend with nothing cached (the fake backend, or
 * before any track has played past halfway).
 */
data class AudioCacheUsage(
    val usageBytes: Long = 0,
    val entryCount: Long = 0,
    val hits: Long = 0,
    val misses: Long = 0,
)
