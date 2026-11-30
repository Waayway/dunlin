package com.vanwaaij.dunlin.domain

import org.junit.Assert.assertEquals
import org.junit.Test

class DurationFormatTest {

    @Test
    fun `clock shows minutes and seconds, and hours once it passes an hour`() {
        assertEquals("0:00", DurationFormat.clock(0))
        assertEquals("0:01", DurationFormat.clock(1_000))
        assertEquals("4:07", DurationFormat.clock(247_000))
        assertEquals("1:02:33", DurationFormat.clock(3_753_000))
    }

    @Test
    fun `clock never shows a negative time`() {
        assertEquals("0:00", DurationFormat.clock(-5_000))
    }

    @Test
    fun `coarse is used for list headers`() {
        assertEquals("0 min", DurationFormat.coarse(0))
        assertEquals("52 min", DurationFormat.coarse(52 * 60_000L))
        assertEquals("1 h 14 min", DurationFormat.coarse(74 * 60_000L))
    }
}
