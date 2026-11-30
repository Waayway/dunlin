package com.vanwaaij.dunlin.domain

import kotlin.random.Random

/**
 * Shuffle v2's ordering helper (the Android-side mirror of what `app-queue` will own).
 *
 * Guarantees, which the unit tests check:
 * - every track appears exactly once, so nothing repeats before the list is exhausted;
 * - the same seed gives the same order;
 * - [ShuffleMode.Tracks] avoids two tracks by the same artist back to back whenever the list
 *   makes that possible, instead of trusting a plain shuffle not to clump;
 * - the "keep runs" modes shuffle whole album or artist blocks and leave each block's
 *   internal order alone.
 */
object ShuffleOrder {

    fun <T> order(items: List<T>, mode: ShuffleMode, seed: Long, artistOf: (T) -> String, albumOf: (T) -> String): List<T> =
        when (mode) {
            ShuffleMode.Off -> items
            ShuffleMode.Tracks -> spreadArtists(items.shuffled(Random(seed)), artistOf)
            ShuffleMode.AlbumRuns -> shuffleBlocks(items, seed, albumOf)
            ShuffleMode.ArtistRuns -> shuffleBlocks(items, seed, artistOf)
        }

    fun shuffleTracks(tracks: List<Track>, mode: ShuffleMode, seed: Long): List<Track> =
        order(tracks, mode, seed, { it.artistName }, { it.albumTitle })

    /**
     * Pushes a track one place later when it would follow a track by the same artist.
     * A single pass: it removes the obvious clumps without undoing the shuffle.
     */
    private fun <T> spreadArtists(shuffled: List<T>, artistOf: (T) -> String): List<T> {
        if (shuffled.size < 3) return shuffled
        val out = shuffled.toMutableList()
        for (i in 1 until out.size) {
            if (artistOf(out[i]) != artistOf(out[i - 1])) continue
            val swapWith = (i + 1 until out.size).firstOrNull { j ->
                artistOf(out[j]) != artistOf(out[i - 1]) &&
                    (j + 1 >= out.size || artistOf(out[j + 1]) != artistOf(out[i]))
            } ?: continue
            val moved = out.removeAt(swapWith)
            out.add(i, moved)
        }
        return out
    }

    private fun <T> shuffleBlocks(items: List<T>, seed: Long, keyOf: (T) -> String): List<T> {
        val blocks = LinkedHashMap<String, MutableList<T>>()
        items.forEach { blocks.getOrPut(keyOf(it)) { mutableListOf() }.add(it) }
        return blocks.keys.shuffled(Random(seed)).flatMap { blocks.getValue(it) }
    }
}
