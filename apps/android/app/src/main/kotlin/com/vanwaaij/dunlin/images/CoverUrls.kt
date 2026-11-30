package com.vanwaaij.dunlin.images

/**
 * Rewrites the size segment of a TIDAL cover URL, and nothing else.
 *
 * A URL from the core looks like
 * `https://resources.tidal.com/images/<a>/<b>/<c>/<d>/<e>/640x640.jpg` — the uuid with its
 * dashes turned into slashes, then a square size, then `.jpg`
 * (`crates/app-core/src/image_id.rs`). This object replaces that one `640x640` with the
 * nearest size at or above what the surface asked for, out of the sizes that kind of image
 * really has ([CoverKind]).
 *
 * Three rules, all of them because a wrong answer here is a blank cover on a phone this
 * host cannot see:
 *
 * 1. **Only a URL of exactly that shape is rewritten.** Anything else — a different host,
 *    a non-square segment, a `.png`, a `fixture://` URL, an empty string — is returned
 *    unchanged. Guessing at the shape of an unknown URL is how you turn a working cover
 *    into a 404.
 * 2. **Only to a size that kind is served at.** Never an arbitrary number.
 * 3. **Nearest up, then clamped to the largest.** A slightly-too-large image is a slightly
 *    slower download; a too-small one is a visibly soft cover, and a non-existent one is
 *    nothing at all.
 *
 * Pure, so `CoverUrlsTest` holds it to all three on the JVM.
 */
object CoverUrls {

    /** The prefix every real cover URL has; see [CoverHost] for why it is checked. */
    const val IMAGES_PREFIX: String = "https://${CoverHost.ALLOWED_HOST}/images/"

    private const val SUFFIX = ".jpg"

    /** Albums, artists, tracks. Mirrors `ImageSize::pixels(ImageKind::Standard)`. */
    val STANDARD_SIZES: List<Int> = listOf(80, 160, 320, 640, 1280)

    /** Playlists. Mirrors `ImageSize::pixels(ImageKind::Playlist)`: no 80, no 1280. */
    val PLAYLIST_SIZES: List<Int> = listOf(160, 320, 640, 1080)

    fun sizesFor(kind: CoverKind): List<Int> = when (kind) {
        CoverKind.Standard -> STANDARD_SIZES
        CoverKind.Playlist -> PLAYLIST_SIZES
    }

    /** [sized] with the tier a surface names rather than a raw pixel count. */
    fun sized(url: String, size: CoverSize, kind: CoverKind): String = sized(url, size.px, kind)

    /**
     * [url] with its size segment replaced by the smallest size of [kind] that is at least
     * [targetPx], or the largest such size when [targetPx] is above all of them. Returns
     * [url] unchanged when it is not a TIDAL square-cover URL.
     */
    fun sized(url: String, targetPx: Int, kind: CoverKind): String {
        if (!url.startsWith(IMAGES_PREFIX) || !url.endsWith(SUFFIX)) return url
        val slash = url.lastIndexOf('/')
        // The prefix already ends in a slash, so a URL with no further slash has no uuid
        // path and no size segment to replace.
        if (slash < IMAGES_PREFIX.length) return url
        val segment = url.substring(slash + 1, url.length - SUFFIX.length)
        val cross = segment.indexOf('x')
        if (cross <= 0) return url
        val width = segment.substring(0, cross).toIntOrNull() ?: return url
        val height = segment.substring(cross + 1).toIntOrNull() ?: return url
        // Only squares. A non-square segment is a shape this code has never seen, and the
        // honest thing to do with it is to leave it alone.
        if (width != height) return url
        val px = nearestUp(targetPx, sizesFor(kind))
        if (px == width) return url
        return url.substring(0, slash + 1) + px + "x" + px + SUFFIX
    }

    /** The smallest entry of [sizes] that is >= [targetPx], else the largest entry. */
    fun nearestUp(targetPx: Int, sizes: List<Int>): Int =
        sizes.firstOrNull { it >= targetPx } ?: sizes.last()
}
