package com.vanwaaij.dunlin.ui.login

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** The local shape check on a pasted redirect link, and the countdown wording with it. */
class RedirectLinkTest {

    @Test
    fun `a real redirect link passes`() {
        assertNull(RedirectLink.problem("https://tidal.com/android/login/auth?code=abc123&state=xyz"))
    }

    @Test
    fun `surrounding whitespace is forgiven`() {
        assertNull(RedirectLink.problem("  https://tidal.com/android/login/auth?code=abc123\n"))
        assertEquals(
            "https://tidal.com/android/login/auth?code=abc123",
            RedirectLink.clean("  https://tidal.com/android/login/auth?code=abc123\n"),
        )
    }

    @Test
    fun `an empty paste says so rather than failing a call`() {
        assertEquals(RedirectLink.EMPTY, RedirectLink.problem("   "))
    }

    @Test
    fun `a sentence or a page title is not a link`() {
        assertEquals(RedirectLink.NOT_A_LINK, RedirectLink.problem("TIDAL sign in complete"))
        assertEquals(RedirectLink.NOT_A_LINK, RedirectLink.problem("tidal.com/android/login/auth?code=a"))
    }

    @Test
    fun `the sign-in url itself carries no code`() {
        assertEquals(
            RedirectLink.NO_CODE,
            RedirectLink.problem("https://login.tidal.com/authorize?code_challenge=abc&client_id=x"),
        )
        assertEquals(RedirectLink.NO_CODE, RedirectLink.problem("https://tidal.com/android/login/auth"))
        assertEquals(RedirectLink.NO_CODE, RedirectLink.problem("https://tidal.com/android/login/auth?code="))
    }

    @Test
    fun `a declined sign-in reports the reason the link carries`() {
        val problem = RedirectLink.problem("https://tidal.com/android/login/auth?error=access_denied")
        assertEquals("The sign-in was refused: access denied", problem)
    }

    @Test
    fun `the countdown is a clock for the eye and a sentence for TalkBack`() {
        assertEquals("5:00", LoginCountdown.clock(300_000))
        assertEquals("0:09", LoginCountdown.clock(8_400))
        assertEquals("0:00", LoginCountdown.clock(0))
        assertEquals("0:00", LoginCountdown.clock(-5_000))
        assertEquals("This code expires in 5 minutes 0 seconds", LoginCountdown.spoken(300_000))
        assertEquals("This code expires in 1 minute 1 seconds", LoginCountdown.spoken(61_000))
        assertEquals("This code expires in 9 seconds", LoginCountdown.spoken(8_400))
        assertEquals("This code has expired", LoginCountdown.spoken(0))
    }

    @Test
    fun `a device code is spelled out one character at a time`() {
        assertEquals("D, U, N, L, 1, N", LoginCountdown.spelled("DUNL1N"))
        assertEquals("A, B, 7", LoginCountdown.spelled("ab7"))
    }
}
