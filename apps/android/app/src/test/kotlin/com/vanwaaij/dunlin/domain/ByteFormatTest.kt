package com.vanwaaij.dunlin.domain

import org.junit.Assert.assertEquals
import org.junit.Test

class ByteFormatTest {

    @Test
    fun `bytes are shown at a sensible scale`() {
        assertEquals("empty", ByteFormat.human(0))
        assertEquals("1 kB", ByteFormat.human(512))
        assertEquals("200 kB", ByteFormat.human(200 * 1024L))
        assertEquals("5 MB", ByteFormat.human(5 * 1024 * 1024L))
        assertEquals("2.0 GB", ByteFormat.human(2 * 1024 * 1024 * 1024L))
    }

    @Test
    fun `a negative byte count is treated as empty, not as a crash`() {
        assertEquals("empty", ByteFormat.human(-1))
    }
}
