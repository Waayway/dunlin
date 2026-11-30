package com.vanwaaij.dunlin.images

import com.vanwaaij.dunlin.domain.Track

/**
 * Which four covers a playlist's 2x2 mosaic is made of.
 *
 * **Distinct album covers, in playlist order.** A playlist that opens with six tracks from
 * the same album would otherwise be four copies of one square, which reads as a bug rather
 * than as a mosaic. Distinct by *album id* and not by URL, because two tracks from one
 * album carry the same cover URL anyway and a null URL must not count as a match for
 * another null one.
 *
 * It takes whatever tracks are already loaded and never asks for more — the whole reason
 * a list row shows a placeholder instead. Pure, so `PlaylistMosaicsTest` can hold it to
 * the order, the distinctness and the "fewer than two is not a mosaic" rule.
 */
object PlaylistMosaics {

    /** A 2x2 needs four; fewer than [MINIMUM] and a single cover is the better picture. */
    const val TILES: Int = 4
    const val MINIMUM: Int = 2

    /**
     * Up to [TILES] `url to id` pairs, one per distinct album, in the order the tracks
     * appear. A track with no cover URL is skipped: a tile that is itself a placeholder
     * adds nothing a single placeholder does not already say.
     */
    fun distinctCovers(tracks: List<Track>): List<Pair<String?, String>> {
        val seen = LinkedHashMap<String, String?>(TILES)
        for (track in tracks) {
            val url = track.coverUrl ?: continue
            val album = track.albumId.value
            if (album in seen) continue
            seen[album] = url
            if (seen.size == TILES) break
        }
        return seen.map { (album, url) -> url to album }
    }
}
