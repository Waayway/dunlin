package com.vanwaaij.dunlin.domain

/**
 * Pure sorting for track lists, the same keys as the desktop sort menu (phase 7b).
 *
 * Two rules worth knowing:
 * - [SortKey.PlaylistOrder] returns the list untouched in ascending order, so "playlist
 *   order" really means "as the backend gave it to us"; descending reverses it.
 * - the sort is stable and every comparison falls back to the original index, so two
 *   tracks with the same key keep their relative order instead of jumping around.
 */
object TrackSorting {

    fun sort(tracks: List<Track>, order: SortOrder): List<Track> {
        if (order.key == SortKey.PlaylistOrder) {
            return if (order.direction == SortDirection.Ascending) tracks else tracks.reversed()
        }
        val ascending = tracks.sortedWith(comparatorFor(order.key))
        return if (order.direction == SortDirection.Ascending) ascending else ascending.reversed()
    }

    private fun comparatorFor(key: SortKey): Comparator<Track> = when (key) {
        SortKey.PlaylistOrder -> Comparator { _, _ -> 0 }
        SortKey.Title -> compareBy(String.CASE_INSENSITIVE_ORDER) { it.title }
        SortKey.Artist -> compareBy(String.CASE_INSENSITIVE_ORDER, Track::artistName)
            .thenBy(String.CASE_INSENSITIVE_ORDER, Track::albumTitle)
            .thenBy(Track::trackNumber)

        SortKey.Album -> compareBy(String.CASE_INSENSITIVE_ORDER, Track::albumTitle)
            .thenBy(Track::discNumber)
            .thenBy(Track::trackNumber)

        SortKey.Duration -> compareBy(Track::durationMs)
        // Tracks with no "added" date sort last in ascending order rather than crashing.
        SortKey.DateAdded -> compareBy(nullsLast()) { it.addedAtEpochSecond }
        SortKey.ReleaseDate -> compareBy(nullsLast()) { it.releaseYear }
        SortKey.Popularity -> compareBy(Track::popularity)
    }

    /** The keys a list offers: only a playlist has a meaningful "playlist order". */
    fun keysFor(hasManualOrder: Boolean): List<SortKey> =
        if (hasManualOrder) SortKey.entries else SortKey.entries.filter { it != SortKey.PlaylistOrder }
}
