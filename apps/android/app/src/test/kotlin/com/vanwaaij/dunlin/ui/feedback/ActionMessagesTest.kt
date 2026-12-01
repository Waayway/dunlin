package com.vanwaaij.dunlin.ui.feedback

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The sentences the owner reads, asserted against the desktop's own
 * (`crates/app-ui/src/favorite_message.rs`) so a refusal is worded identically on both
 * machines.
 */
class ActionMessagesTest {

    @Test
    fun `a refused like names the track and the reason`() {
        assertEquals(
            "Couldn't like \"Static Bloom\": HTTP 403 Forbidden: {\"userMessage\":\"nope\"}",
            ActionMessages.failure(
                action = UserAction.LikeTrack,
                reason = "HTTP 403 Forbidden: {\"userMessage\":\"nope\"}",
                subject = "Static Bloom",
            ),
        )
    }

    @Test
    fun `removing a like says unlike`() {
        assertEquals(
            "Couldn't unlike \"Static Bloom\": HTTP 500",
            ActionMessages.failure(UserAction.UnlikeTrack, "HTTP 500", "Static Bloom"),
        )
    }

    @Test
    fun `the heart's direction picks the verb`() {
        assertEquals(UserAction.LikeTrack, UserAction.favorite(adding = true))
        assertEquals(UserAction.UnlikeTrack, UserAction.favorite(adding = false))
    }

    @Test
    fun `a missing title falls back to the kind`() {
        assertEquals(
            "Couldn't like this track: HTTP 500",
            ActionMessages.failure(UserAction.LikeTrack, "HTTP 500", "   "),
        )
        assertEquals(
            "Couldn't like this track: HTTP 500",
            ActionMessages.failure(UserAction.LikeTrack, "HTTP 500", null),
        )
    }

    @Test
    fun `a failed id load is about no one track`() {
        assertEquals(
            "Couldn't load your favourites: network error: down",
            ActionMessages.failure(UserAction.LoadFavorites, "network error: down"),
        )
    }

    @Test
    fun `an action whose backend already speaks english is shown unchanged`() {
        assertEquals(
            "AI tracks are off: turn on to play",
            ActionMessages.failure(UserAction.Play, "AI tracks are off: turn on to play"),
        )
    }

    @Test
    fun `a very long title is cut to sixty characters`() {
        val message = ActionMessages.failure(UserAction.LikeTrack, "HTTP 1", "a".repeat(200))
        assertEquals("Couldn't like \"${"a".repeat(ActionMessages.TITLE_CHARS)}…\": HTTP 1", message)
    }

    @Test
    fun `a very long reason is cut to one line`() {
        val reason = "HTTP 500\n" + "b".repeat(400)
        val message = ActionMessages.failure(UserAction.LikeTrack, reason, "Song")
        assertTrue(message.startsWith("Couldn't like \"Song\": HTTP 500 bbb"))
        assertTrue(message.endsWith("…"))
        assertFalse(message.contains("\n"))
        // "HTTP 500 " plus the kept b's, and nothing more than the limit.
        assertEquals(
            ActionMessages.REASON_CHARS,
            message.removePrefix("Couldn't like \"Song\": ").removeSuffix("…").length,
        )
    }

    @Test
    fun `a pretty printed body becomes one line`() {
        assertEquals(
            "Couldn't like \"Song\": HTTP 400 { \"status\": 400 }",
            ActionMessages.failure(
                UserAction.LikeTrack,
                "HTTP 400 {\n  \"status\": 400\n}",
                "Song",
            ),
        )
    }

    @Test
    fun `an empty reason still says something`() {
        assertEquals(
            "Couldn't like \"Song\": ${ActionMessages.NO_REASON}",
            ActionMessages.failure(UserAction.LikeTrack, "", "Song"),
        )
        assertEquals(ActionMessages.NO_REASON, ActionMessages.failure(UserAction.Play, " \n "))
    }

    @Test
    fun `a title is cut on a code point boundary, never inside a surrogate pair`() {
        // Each of these is one code point and two UTF-16 units: a naive substring at 60
        // would split the 30th in half and render a replacement glyph.
        val title = "🎵".repeat(100)
        val message = ActionMessages.failure(UserAction.LikeTrack, "HTTP 1", title)
        val kept = message.removePrefix("Couldn't like \"").removeSuffix("…\": HTTP 1")
        assertEquals(ActionMessages.TITLE_CHARS, kept.codePointCount(0, kept.length))
        assertFalse("the cut left half a character", kept.last().isHighSurrogate())
    }

    @Test
    fun `retry is only eligible for an idempotent action`() {
        assertTrue(UserAction.LikeTrack.idempotent)
        assertTrue(UserAction.UnlikeTrack.idempotent)
        assertTrue(UserAction.LoadFavorites.idempotent)
        assertTrue(UserAction.Seek.idempotent)
        assertFalse(UserAction.Enqueue.idempotent)
        assertFalse(UserAction.RemoveFromQueue.idempotent)
    }
}
