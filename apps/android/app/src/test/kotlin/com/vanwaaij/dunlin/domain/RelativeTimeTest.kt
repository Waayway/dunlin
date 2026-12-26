package com.vanwaaij.dunlin.domain

import org.junit.Assert.assertEquals
import org.junit.Test

class RelativeTimeTest {

    private val now = 1_700_000_000L

    private fun ago(seconds: Long) = RelativeTime.of(now, now - seconds)

    @Test
    fun `every band reads the way the desktop history page does`() {
        val minute = 60L
        val hour = 60 * minute
        val day = 24 * hour
        assertEquals("just now", ago(0))
        assertEquals("just now", ago(30))
        assertEquals("1 minute ago", ago(minute))
        assertEquals("14 minutes ago", ago(14 * minute))
        assertEquals("59 minutes ago", ago(59 * minute))
        assertEquals("1 hour ago", ago(hour))
        assertEquals("3 hours ago", ago(3 * hour))
        assertEquals("23 hours ago", ago(23 * hour))
        assertEquals("yesterday", ago(day))
        assertEquals("6 days ago", ago(6 * day))
        assertEquals("13 days ago", ago(13 * day))
        assertEquals("3 weeks ago", ago(21 * day))
    }

    @Test
    fun `a play the clock has not reached yet reads as just now, not a negative age`() {
        assertEquals("just now", RelativeTime.of(now, now + 3_600))
    }
}
