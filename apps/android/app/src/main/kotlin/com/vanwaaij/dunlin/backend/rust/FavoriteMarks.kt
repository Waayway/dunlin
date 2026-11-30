package com.vanwaaij.dunlin.backend.rust

import com.vanwaaij.dunlin.domain.Track

/**
 * Which tracks the heart is filled for.
 *
 * The Rust core has no `is_favorite` on a track: favourites are a list
 * (`LibraryPage.favorite_tracks`) and `set_favorite` is a command. The UI, though, draws a
 * heart on every row, so the adapter keeps the set of favourite ids it has seen and marks
 * tracks on the way out.
 *
 * Deliberately not a cache with an expiry: it is filled by every `library()` call and
 * updated the instant `setFavorite` succeeds, so what the user just tapped is right
 * immediately and the rest is as fresh as the last library load. Empty until the first
 * `library()`, which means an unvisited Collection tab leaves hearts hollow — the same
 * thing the desktop does before its library is loaded.
 */
internal class FavoriteMarks {

    private val ids = java.util.concurrent.ConcurrentHashMap<String, Boolean>()

    /** Replaces what is known from a fresh library snapshot. */
    fun replaceFrom(favorites: List<Track>) {
        val fresh = favorites.map { it.id.value }.toSet()
        // Only the removals that this snapshot contradicts are dropped: an id the user
        // favourited a moment ago may not be in a snapshot taken before the tap.
        ids.keys.removeAll { it !in fresh && ids[it] == true }
        fresh.forEach { ids[it] = true }
    }

    fun set(trackId: String, favorite: Boolean) {
        ids[trackId] = favorite
    }

    fun mark(track: Track): Track {
        val known = ids[track.id.value] ?: return track
        return if (known == track.isFavorite) track else track.copy(isFavorite = known)
    }

    fun mark(tracks: List<Track>): List<Track> = if (ids.isEmpty()) tracks else tracks.map(::mark)
}
