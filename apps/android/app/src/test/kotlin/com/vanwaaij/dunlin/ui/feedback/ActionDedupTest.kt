package com.vanwaaij.dunlin.ui.feedback

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** The three-second window, on a hand-advanced clock. */
class ActionDedupTest {

    private val dedup = ActionDedup()

    @Test
    fun `the first time is always shown`() {
        assertTrue(dedup.admits("Couldn't like \"Song\": HTTP 500", 0))
    }

    @Test
    fun `the same message inside the window is swallowed`() {
        val message = "Couldn't like \"Song\": HTTP 500"
        assertTrue(dedup.admits(message, 1_000))
        assertFalse(dedup.admits(message, 1_001))
        assertFalse(dedup.admits(message, 3_999))
    }

    @Test
    fun `the same message after the window is shown again`() {
        val message = "Couldn't like \"Song\": HTTP 500"
        assertTrue(dedup.admits(message, 1_000))
        assertFalse(dedup.admits(message, 2_000))
        // Exactly the window later: the window is the gap since the last *shown* card.
        assertTrue(dedup.admits(message, 1_000 + ActionDedup.WINDOW_MS))
    }

    @Test
    fun `two different tracks refused for the same reason are two messages`() {
        assertTrue(dedup.admits("Couldn't like \"A\": HTTP 500", 0))
        assertTrue(dedup.admits("Couldn't like \"B\": HTTP 500", 1))
    }

    @Test
    fun `an old message is forgotten rather than kept for ever`() {
        repeat(100) { assertTrue(dedup.admits("message $it", it * 10L)) }
        assertTrue(dedup.admits("message 0", 1_000_000))
        // Everything older than the window was dropped on that last call, so the map is
        // the one message just shown and not a hundred-entry leak.
        assertEquals(1, dedup.remembered)
    }
}
