package com.vanwaaij.dunlin.domain

/**
 * A track in the queue. The id is per-entry, not per-track: the same track may appear twice
 * and the UI must be able to tell the two rows apart.
 */
data class QueueItem(
    val entryId: String,
    val track: Track,
    /** Where this entry came from (phase 25/D18) — the queue screen's "Recommended"
     * sub-heading keys off the first [QueueOrigin.Autoplay] entry (F-17). */
    val origin: QueueOrigin = QueueOrigin.Context,
)
