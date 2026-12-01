package com.vanwaaij.dunlin.ui.theme

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Test

/**
 * The cover placeholder's hues, against the desktop's `gradient_cover`
 * (`crates/app-ui/src/components/cover.rs:15-26`).
 *
 * The expected numbers are worked out from the Rust by hand, so this test fails if the port
 * drifts in either direction — a different fold, a different seed encoding, or signed bytes
 * (the classic one: Kotlin's `Byte` is signed where Rust's `u8` is not, so a non-ASCII id
 * would hash differently without the `and 0xFF`).
 *
 *   "abc": hash = ((97 * 31 + 98) * 31 + 99) = 96354
 *          96354 % 360 = 234;  96354 / 7 = 13764;  13764 % 360 = 84
 *   "a":   hash = 97; 97 % 360 = 97; 97 / 7 = 13; 13 % 360 = 13
 *   "":    hash = 0 -> both hues 0
 */
class CoverGradientTest {

    @Test
    fun `the hues are the desktop's hues`() {
        assertEquals(234f to 84f, coverHues("abc"))
        assertEquals(97f to 13f, coverHues("a"))
        assertEquals(0f to 0f, coverHues(""))
    }

    @Test
    fun `a byte over 127 is unsigned, as it is in Rust`() {
        // "é" is 0xC3 0xA9 in UTF-8: 195 * 31 + 169 = 6214, not (-61 * 31) + (-87).
        assertEquals((6214 % 360).toFloat(), coverHues("é").first)
    }

    @Test
    fun `the same id is the same colour and a different one is not`() {
        assertEquals(coverHues("album-1"), coverHues("album-1"))
        assertNotEquals(coverHues("album-1"), coverHues("album-2"))
    }

    @Test
    fun `every hue is a degree on the wheel`() {
        listOf("", "a", "album-1", "pl-99", "track-abcdef", "é").forEach { seed ->
            val (a, b) = coverHues(seed)
            assertEquals(true, a in 0f..359f && b in 0f..359f)
        }
    }
}
