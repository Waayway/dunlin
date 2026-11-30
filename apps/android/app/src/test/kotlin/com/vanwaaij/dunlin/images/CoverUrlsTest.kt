package com.vanwaaij.dunlin.images

import org.junit.Assert.assertEquals
import org.junit.Test

/**
 * The size rewrite. Every row here is a cover that is blank on a phone if the rule is
 * wrong, which is why "pass it through unchanged" is tested as hard as the rewrite itself.
 */
class CoverUrlsTest {

    private val uuid = "abcd1234/ef56/7890/abcd/ef1234567890"
    private fun url(px: Int) = "https://resources.tidal.com/images/$uuid/${px}x$px.jpg"

    @Test
    fun `a 640 url becomes the row size for a standard cover`() {
        assertEquals(url(160), CoverUrls.sized(url(640), CoverSize.Row, CoverKind.Standard))
    }

    @Test
    fun `the card size is 320 and the header size is 640`() {
        assertEquals(url(320), CoverUrls.sized(url(640), CoverSize.Card, CoverKind.Standard))
        assertEquals(url(640), CoverUrls.sized(url(160), CoverSize.Header, CoverKind.Standard))
    }

    @Test
    fun `now playing asks for the largest standard variant`() {
        assertEquals(url(1280), CoverUrls.sized(url(640), CoverSize.Full, CoverKind.Standard))
    }

    @Test
    fun `a playlist has no 80px variant so the row size is 160`() {
        assertEquals(url(160), CoverUrls.sized(url(640), 80, CoverKind.Playlist))
        assertEquals(url(160), CoverUrls.sized(url(640), 1, CoverKind.Playlist))
    }

    @Test
    fun `a playlist has no 1280px variant so the largest is 1080`() {
        assertEquals(url(1080), CoverUrls.sized(url(640), CoverSize.Full, CoverKind.Playlist))
    }

    @Test
    fun `an exact size is left alone rather than rewritten to itself`() {
        val exact = url(320)
        assertEquals(exact, CoverUrls.sized(exact, 320, CoverKind.Standard))
    }

    @Test
    fun `a size between two variants rounds up`() {
        assertEquals(url(320), CoverUrls.sized(url(640), 161, CoverKind.Standard))
        assertEquals(url(640), CoverUrls.sized(url(160), 321, CoverKind.Standard))
    }

    @Test
    fun `a size above every variant clamps to the largest`() {
        assertEquals(url(1280), CoverUrls.sized(url(160), 4000, CoverKind.Standard))
        assertEquals(url(1080), CoverUrls.sized(url(160), 4000, CoverKind.Playlist))
    }

    @Test
    fun `a url on another host passes through unchanged`() {
        val other = "https://example.com/images/$uuid/640x640.jpg"
        assertEquals(other, CoverUrls.sized(other, 160, CoverKind.Standard))
    }

    @Test
    fun `a playlist custom image url passes through unchanged`() {
        // `customImageUrl` is a complete URL TIDAL generated; its shape is not ours to
        // guess at, and the Rust side (`ImageSource::Url`) carries it verbatim too.
        val custom = "https://resources.tidal.com/images/custom/portrait.jpg"
        assertEquals(custom, CoverUrls.sized(custom, 160, CoverKind.Playlist))
    }

    @Test
    fun `a non-square segment passes through unchanged`() {
        val wide = "https://resources.tidal.com/images/$uuid/1280x720.jpg"
        assertEquals(wide, CoverUrls.sized(wide, 160, CoverKind.Standard))
    }

    @Test
    fun `a non-numeric segment passes through unchanged`() {
        val odd = "https://resources.tidal.com/images/$uuid/bigxbig.jpg"
        assertEquals(odd, CoverUrls.sized(odd, 160, CoverKind.Standard))
    }

    @Test
    fun `a non-jpg passes through unchanged`() {
        val png = "https://resources.tidal.com/images/$uuid/640x640.png"
        assertEquals(png, CoverUrls.sized(png, 160, CoverKind.Standard))
    }

    @Test
    fun `a fixture url and an empty string pass through unchanged`() {
        assertEquals("fixture://album/3", CoverUrls.sized("fixture://album/3", 160, CoverKind.Standard))
        assertEquals("", CoverUrls.sized("", 160, CoverKind.Standard))
    }

    @Test
    fun `the size sets are exactly the ones the Rust core can produce`() {
        // `app_core::ImageSize::pixels` — see images/CoverKind.kt for why not 480 and 750.
        assertEquals(listOf(80, 160, 320, 640, 1280), CoverUrls.sizesFor(CoverKind.Standard))
        assertEquals(listOf(160, 320, 640, 1080), CoverUrls.sizesFor(CoverKind.Playlist))
    }

    @Test
    fun `every CoverSize resolves to a real variant of both kinds`() {
        for (size in CoverSize.entries) {
            for (kind in CoverKind.entries) {
                val rewritten = CoverUrls.sized(url(640), size, kind)
                val px = CoverUrls.nearestUp(size.px, CoverUrls.sizesFor(kind))
                assertEquals(url(px), rewritten)
            }
        }
    }
}
