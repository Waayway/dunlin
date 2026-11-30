package com.vanwaaij.dunlin.images

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The allow-list. Each of the rejected rows below is a URL that would otherwise become a
 * network request to somewhere this app has no business reaching, on the strength of a
 * string that arrived from a server.
 */
class CoverHostTest {

    @Test
    fun `a tidal https cover is allowed`() {
        assertTrue(CoverHost.isAllowed("https://resources.tidal.com/images/a/b/640x640.jpg"))
    }

    @Test
    fun `http is rejected even on the right host`() {
        val verdict = CoverHost.verdict("http://resources.tidal.com/images/a/640x640.jpg")
        assertTrue(verdict is CoverHost.Verdict.Rejected)
        assertTrue((verdict as CoverHost.Verdict.Rejected).reason.contains("not https"))
    }

    @Test
    fun `another host is rejected`() {
        assertFalse(CoverHost.isAllowed("https://example.com/images/a/640x640.jpg"))
    }

    @Test
    fun `a subdomain of the allowed host is rejected`() {
        assertFalse(CoverHost.isAllowed("https://evil.resources.tidal.com/a.jpg"))
    }

    @Test
    fun `the allowed host as a prefix of another is rejected`() {
        assertFalse(CoverHost.isAllowed("https://resources.tidal.com.evil.test/a.jpg"))
    }

    @Test
    fun `the allowed host in the path is rejected`() {
        assertFalse(CoverHost.isAllowed("https://evil.test/resources.tidal.com/a.jpg"))
    }

    @Test
    fun `userinfo does not smuggle a host past the check`() {
        // The real host of this URL is evil.test; the part before the @ is a username.
        assertFalse(CoverHost.isAllowed("https://resources.tidal.com@evil.test/a.jpg"))
    }

    @Test
    fun `a port on the allowed host is rejected`() {
        assertFalse(CoverHost.isAllowed("https://resources.tidal.com:8443/a.jpg"))
    }

    @Test
    fun `a blank url is rejected and says so`() {
        assertEquals(CoverHost.Verdict.Rejected("empty URL"), CoverHost.verdict("   "))
    }

    @Test
    fun `a fixture url is its own verdict and is never allowed on the network`() {
        assertEquals(CoverHost.Verdict.Fixture, CoverHost.verdict("fixture://album/3"))
        assertFalse(CoverHost.isAllowed("fixture://album/3"))
    }

    @Test
    fun `a scheme-only url has no host`() {
        assertEquals(null, CoverHost.hostOf("https://"))
        assertEquals(null, CoverHost.hostOf("ftp://resources.tidal.com/a.jpg"))
    }

    @Test
    fun `the host stops at the first path query or fragment`() {
        assertEquals("resources.tidal.com", CoverHost.hostOf("https://resources.tidal.com/a"))
        assertEquals("resources.tidal.com", CoverHost.hostOf("https://resources.tidal.com?a=1"))
        assertEquals("resources.tidal.com", CoverHost.hostOf("https://resources.tidal.com#a"))
    }

    @Test
    fun `the allowed host is the same one the Rust image loader uses`() {
        // `app_images::DEFAULT_ALLOWED_HOST`. If these two ever disagree, the phone and the
        // desktop show covers from different places.
        assertEquals("resources.tidal.com", CoverHost.ALLOWED_HOST)
    }
}
