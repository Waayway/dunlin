package com.vanwaaij.dunlin.images

/**
 * The arithmetic behind the fake backend's generated covers, with no Android in it.
 *
 * `FixtureCatalogue` hands out `fixture://album/3`-style URLs that resolve nowhere, which
 * is the whole point: the debug build has no network and no account. Before this phase
 * every cover was a gradient, so those URLs never mattered. Now that `CoverArt` loads
 * images, a fixture URL must still produce *the same picture it always did* rather than a
 * failed request — hence [FixtureCoverFetcher], and hence these pure functions for the
 * part worth testing.
 */
object FixtureCovers {

    /** The side of the bitmap drawn for a fixture URL; a gradient needs no more. */
    const val TILE_PX: Int = 256

    /** True for the URLs [FixtureCoverFetcher] claims, and only those. */
    fun handles(url: String): Boolean = url.startsWith(CoverHost.FIXTURE_SCHEME)

    /** `fixture://album/3#B` -> `"B"`; no fragment -> `""`. */
    fun initialIn(url: String): String {
        val hash = url.indexOf('#')
        return if (hash < 0 || hash == url.length - 1) "" else url.substring(hash + 1)
    }

    /** `fixture://album/3#B` -> `fixture://album/3`: what the gradient is seeded from. */
    fun seedOf(url: String): String = url.substringBefore('#')

    /**
     * Two sRGB colours for the gradient of [seed], as `0xAARRGGBB`.
     *
     * The same shape as the placeholder's: a tinted corner fading to a flat base, with the
     * tint derived from the id so one album always looks like itself. The hash is the same
     * `acc * 31 + c.code` walk `CoverArt` has always used, so a fixture item keeps the
     * character it had — it cannot be the *identical* colour, because the placeholder mixes
     * the live Material scheme and a fetcher has no theme to read.
     */
    fun gradient(seed: String): Pair<Int, Int> {
        // The hue is spread by [HUE_STEP] before the modulo. Without it, `fixture://album/3`
        // and `fixture://album/4` — whose hashes differ by exactly one, because the id is
        // the last character the fold sees — land one degree apart, which rounds to the
        // same three bytes and makes a fixture shelf one flat colour.
        val hue = (((hashOf(seed) % 360) * HUE_STEP) % 360) / 360f
        return opaque(hsv(hue, SATURATION, VALUE_TOP)) to opaque(hsv(hue, SATURATION, VALUE_BOTTOM))
    }

    /** The id hash `CoverArt.tintFor` uses, folded to a non-negative int. */
    fun hashOf(seed: String): Int = seed.fold(7) { acc, c -> acc * 31 + c.code } and 0x7fffffff

    /** Coprime with 360, so consecutive ids are nearly a third of the wheel apart. */
    private const val HUE_STEP = 97

    private const val SATURATION = 0.32f
    private const val VALUE_TOP = 0.46f
    private const val VALUE_BOTTOM = 0.22f

    private fun opaque(rgb: Int): Int = rgb or (0xFF shl 24)

    /** A tiny HSV->RGB, so this file needs no `android.graphics.Color`. */
    private fun hsv(hue: Float, saturation: Float, value: Float): Int {
        val sector = (hue * 6f).toInt().coerceIn(0, 5)
        val offset = hue * 6f - sector
        val p = value * (1 - saturation)
        val q = value * (1 - saturation * offset)
        val t = value * (1 - saturation * (1 - offset))
        val (r, g, b) = when (sector) {
            0 -> Triple(value, t, p)
            1 -> Triple(q, value, p)
            2 -> Triple(p, value, t)
            3 -> Triple(p, q, value)
            4 -> Triple(t, p, value)
            else -> Triple(value, p, q)
        }
        return (byteOf(r) shl 16) or (byteOf(g) shl 8) or byteOf(b)
    }

    private fun byteOf(component: Float): Int = (component * 255f).toInt().coerceIn(0, 255)
}
