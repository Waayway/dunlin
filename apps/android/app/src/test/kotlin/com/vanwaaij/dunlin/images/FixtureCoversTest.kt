package com.vanwaaij.dunlin.images

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The fake backend's generated covers. The `Canvas` half cannot run here; this is
 * everything that decides *what* gets drawn.
 */
class FixtureCoversTest {

    @Test
    fun `only fixture urls are claimed`() {
        assertTrue(FixtureCovers.handles("fixture://album/3"))
        assertFalse(FixtureCovers.handles("https://resources.tidal.com/images/a/640x640.jpg"))
        assertFalse(FixtureCovers.handles("file:///fixture://album/3"))
    }

    @Test
    fun `the initial comes out of the fragment`() {
        assertEquals("B", FixtureCovers.initialIn("fixture://album/3#B"))
        assertEquals("", FixtureCovers.initialIn("fixture://album/3"))
        assertEquals("", FixtureCovers.initialIn("fixture://album/3#"))
    }

    @Test
    fun `the gradient is seeded by the url without its fragment`() {
        assertEquals("fixture://album/3", FixtureCovers.seedOf("fixture://album/3#B"))
        assertEquals(
            FixtureCovers.gradient("fixture://album/3"),
            FixtureCovers.gradient(FixtureCovers.seedOf("fixture://album/3#Z")),
        )
    }

    @Test
    fun `the same id always gets the same gradient and different ids usually differ`() {
        assertEquals(
            FixtureCovers.gradient("fixture://album/3"),
            FixtureCovers.gradient("fixture://album/3"),
        )
        assertNotEquals(
            FixtureCovers.gradient("fixture://album/3"),
            FixtureCovers.gradient("fixture://album/4"),
        )
    }

    @Test
    fun `both gradient stops are fully opaque`() {
        val (top, bottom) = FixtureCovers.gradient("fixture://album/3")
        assertEquals(0xFF, top ushr 24)
        assertEquals(0xFF, bottom ushr 24)
    }

    @Test
    fun `the hash is the one CoverArt uses and is never negative`() {
        val expected = "fixture://album/3".fold(7) { acc, c -> acc * 31 + c.code } and 0x7fffffff
        assertEquals(expected, FixtureCovers.hashOf("fixture://album/3"))
        assertTrue(FixtureCovers.hashOf("a very long id that overflows an int many times") >= 0)
    }
}
