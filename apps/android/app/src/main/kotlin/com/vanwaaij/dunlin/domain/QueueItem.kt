package com.vanwaaij.dunlin.domain

/**
 * A track in the queue. The id is per-entry, not per-track: the same track may appear twice
 * and the UI must be able to tell the two rows apart.
 */
data class QueueItem(
    val entryId: String,
    val track: Track,
)
