package com.vanwaaij.dunlin.ui.nav

import androidx.compose.ui.unit.dp
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class WidthClassTest {

    @Test
    fun `the Material breakpoints decide the class`() {
        assertEquals(WidthClass.Compact, WidthClass.of(360.dp))
        assertEquals(WidthClass.Compact, WidthClass.of(599.dp))
        assertEquals(WidthClass.Medium, WidthClass.of(600.dp))
        assertEquals(WidthClass.Medium, WidthClass.of(839.dp))
        assertEquals(WidthClass.Expanded, WidthClass.of(840.dp))
        assertEquals(WidthClass.Expanded, WidthClass.of(1_280.dp))
    }

    @Test
    fun `only compact gets the bottom bar and only expanded gets two panes`() {
        assertTrue(WidthClass.Compact.usesBottomBar)
        assertFalse(WidthClass.Medium.usesBottomBar)
        assertFalse(WidthClass.Expanded.usesBottomBar)

        assertFalse(WidthClass.Compact.usesTwoPanes)
        assertFalse(WidthClass.Medium.usesTwoPanes)
        assertTrue(WidthClass.Expanded.usesTwoPanes)
    }
}
