package com.vanwaaij.dunlin.domain

/**
 * The local track cache setting (D17/phase 22b): off by default, since caching played
 * music is against TIDAL's terms and is the owner's own, informed reversal of that for
 * builds he makes himself. Turning it on keeps a complete copy of every track played to
 * completion (or past halfway) in the app's private storage, up to [limit], replayed
 * from disk with no network needed.
 */
data class AudioCacheSettings(
    val enabled: Boolean = false,
    val limit: AudioCacheLimit = AudioCacheLimit.FiveGb,
)
