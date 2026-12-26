package com.vanwaaij.dunlin.domain

/**
 * Pure sorting for track lists, the same keys as the desktop sort menu (phase 7b).
 *
 * Two rules worth knowing:
 * - [SortKey.PlaylistOrder] and [SortKey.RecentlyPlayed] return the list untouched in
 *   ascending order, so "playlist order"/"recently played" really means "as the backend
 *   gave it to us" (the core already hands history back newest first); descending
 *   reverses it.
 * - the sort is stable and every comparison falls back to the original index, so two
 *   tracks with the same key keep their relative order instead of jumping around.
 */
object TrackSorting {

    fun sort(tracks: List<Track>, order: SortOrder): List<Track> = sortBy(tracks, order) { it }

    /**
     * Sorts anything that carries a [Track], keeping the whole element together rather
     * than just the track -- which is what a history row needs, since the same track can
     * appear more than once and each play still has its own time.
     */
    fun <T> sortBy(items: List<T>, order: SortOrder, trackOf: (T) -> Track): List<T> {
        if (order.key == SortKey.PlaylistOrder || order.key == SortKey.RecentlyPlayed) {
            return if (order.direction == SortDirection.Ascending) items else items.reversed()
        }
        val ascending = items.sortedWith(compareBy(comparatorFor(order.key), trackOf))
        return if (order.direction == SortDirection.Ascending) ascending else ascending.reversed()
    }

    private fun comparatorFor(key: SortKey): Comparator<Track> = when (key) {
        SortKey.PlaylistOrder, SortKey.RecentlyPlayed -> Comparator { _, _ -> 0 }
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

    /**
     * The keys a list offers: only a playlist has a meaningful "playlist order", and only
     * history has a play time to be "recently played" by.
     */
    fun keysFor(hasManualOrder: Boolean, hasPlayHistory: Boolean = false): List<SortKey> =
        SortKey.entries.filter {
            (hasManualOrder || it != SortKey.PlaylistOrder) &&
                (hasPlayHistory || it != SortKey.RecentlyPlayed)
        }
}
