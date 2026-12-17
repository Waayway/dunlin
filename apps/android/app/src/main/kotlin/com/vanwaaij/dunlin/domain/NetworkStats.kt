package com.vanwaaij.dunlin.domain

/**
 * How much the network side of playback has had to wait, since the player started — the
 * counterpart to [com.vanwaaij.dunlin.audio.AudioSinkReport]'s underrun count (D17/phase
 * 22a). Both zero on a backend with nothing to report (the fake backend, or before
 * anything has played).
 */
data class NetworkStats(
    val stalls: Long,
    val waitedMs: Long,
)
