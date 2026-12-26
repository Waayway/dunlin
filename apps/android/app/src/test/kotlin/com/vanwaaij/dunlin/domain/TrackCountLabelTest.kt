package com.vanwaaij.dunlin.domain

import org.junit.Assert.assertEquals
import org.junit.Test

class TrackCountLabelTest {

    @Test
    fun `one track is singular, everything else is plural`() {
        assertEquals("1 track", trackCountLabel(1))
        assertEquals("0 tracks", trackCountLabel(0))
        assertEquals("2 tracks", trackCountLabel(2))
        assertEquals("60 tracks", trackCountLabel(60))
    }
}
