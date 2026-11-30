package com.vanwaaij.dunlin.domain

import androidx.compose.runtime.Immutable

/** One line of lyrics; [atMs] is null for unsynced lyrics. */
data class LyricsLine(
    val atMs: Long?,
    val text: String,
)

@Immutable
data class Lyrics(
    val trackId: TrackId,
    val lines: List<LyricsLine>,
    val isSynced: Boolean,
    /** Who supplied them, for the attribution line TIDAL's provider requires. */
    val provider: String? = null,
) {
    /** Index of the line that should be highlighted at [positionMs], or null. */
    fun activeLineAt(positionMs: Long): Int? {
        if (!isSynced) return null
        var found: Int? = null
        lines.forEachIndexed { index, line ->
            val at = line.atMs ?: return@forEachIndexed
            if (at <= positionMs) found = index
        }
        return found
    }
}
