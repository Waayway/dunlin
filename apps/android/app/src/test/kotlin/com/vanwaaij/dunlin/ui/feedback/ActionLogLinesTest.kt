package com.vanwaaij.dunlin.ui.feedback

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * What may and may not reach logcat. The owner is told to paste
 * `adb logcat -s DunlinAction DunlinCore` into a message, so these are the assertions that
 * make that safe advice.
 */
class ActionLogLinesTest {

    @Test
    fun `the line names the action, the track and the reason`() {
        assertEquals(
            "LikeTrack refused (track 1234): HTTP 403 Forbidden: {\"status\":403}",
            ActionLogLines.failure(
                UserAction.LikeTrack,
                subjectId = "1234",
                reason = "HTTP 403 Forbidden: {\"status\":403}",
            ),
        )
    }

    @Test
    fun `an action about no one track names no track`() {
        assertEquals(
            "LoadFavorites refused: HTTP 500",
            ActionLogLines.failure(UserAction.LoadFavorites, reason = "HTTP 500"),
        )
        assertEquals(
            "LoadFavorites refused: HTTP 500",
            ActionLogLines.failure(UserAction.LoadFavorites, subjectId = "  ", reason = "HTTP 500"),
        )
    }

    @Test
    fun `a url query string is removed, path and all`() {
        val line = ActionLogLines.safe(
            "http error for https://api.tidal.com/v1/users/4711/favorites/tracks" +
                "?countryCode=NL&sessionId=abc: refused",
        )
        assertFalse(line.contains("countryCode"))
        assertFalse(line.contains("sessionId"))
        assertTrue(line.contains(ActionLogLines.QUERY_REMOVED))
    }

    @Test
    fun `a bearer token is removed`() {
        val line = ActionLogLines.safe("401 with Bearer eyJhbGciOi.J9-abc_123=/+ in the header")
        assertFalse(line.contains("eyJhbGciOi"))
        assertEquals("401 with ${ActionLogLines.TOKEN_REMOVED} in the header", line)
    }

    @Test
    fun `the cause is kept whole and on one line`() {
        val reason = "HTTP 500\n  " + "b".repeat(400)
        val safe = ActionLogLines.safe(reason)
        assertFalse(safe.contains("\n"))
        assertTrue(safe.endsWith("b".repeat(400)))
    }
}
