package com.vanwaaij.dunlin.ui.motion

import com.vanwaaij.dunlin.ui.nav.Routes
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The motion constants and the rule that picks between them. Pure Kotlin, so the numbers
 * the owner judges on the phone are the numbers this test guards.
 */
class MotionTest {

    @Test
    fun `no animation lasts longer than the ceiling`() {
        Motion.durationsMs.forEach { duration ->
            assertTrue("$duration ms is over the ceiling", duration <= Motion.MAX_DURATION_MS)
        }
    }

    @Test
    fun `even the sequential fade-through fits inside the ceiling`() {
        assertEquals(240, Motion.TOP_LEVEL_TOTAL_MS)
        assertTrue(Motion.TOP_LEVEL_TOTAL_MS <= Motion.MAX_DURATION_MS)
    }

    @Test
    fun `a top-level switch is quicker than a drill-down`() {
        assertTrue(Motion.TOP_LEVEL_ENTER_MS < Motion.DRILL_DOWN_MS)
        assertTrue(Motion.TOP_LEVEL_EXIT_MS < Motion.DRILL_DOWN_MS)
    }

    @Test
    fun `the pop out of Now Playing is quicker than the push into it`() {
        assertTrue(Motion.NOW_PLAYING_EXIT_MS < Motion.NOW_PLAYING_ENTER_MS)
    }

    @Test
    fun `a drill-down slides a fraction of the width, not the whole of it`() {
        assertTrue(Motion.DRILL_DOWN_SLIDE_FRACTION > 0f)
        assertTrue(Motion.DRILL_DOWN_SLIDE_FRACTION <= 0.5f)
    }

    @Test
    fun `switching between bottom-bar destinations fades through`() {
        assertEquals(MotionKind.TopLevel, Motion.kindFor(Routes.HOME, Routes.SEARCH))
        assertEquals(MotionKind.TopLevel, Motion.kindFor(Routes.SETTINGS, Routes.HISTORY))
        assertEquals(MotionKind.TopLevel, Motion.kindFor(Routes.COLLECTION, Routes.HOME))
    }

    @Test
    fun `opening a detail page or the queue is a drill-down`() {
        assertEquals(MotionKind.DrillDown, Motion.kindFor(Routes.HOME, Routes.ALBUM))
        assertEquals(MotionKind.DrillDown, Motion.kindFor(Routes.SEARCH, Routes.ARTIST))
        assertEquals(MotionKind.DrillDown, Motion.kindFor(Routes.SEARCH, Routes.PLAYLIST))
        assertEquals(MotionKind.DrillDown, Motion.kindFor(Routes.HOME, Routes.QUEUE))
        // And the pop back out uses the same kind, which is what makes it symmetrical.
        assertEquals(MotionKind.DrillDown, Motion.kindFor(Routes.ALBUM, Routes.HOME))
    }

    @Test
    fun `Now Playing wins over both other kinds, in both directions`() {
        assertEquals(MotionKind.NowPlaying, Motion.kindFor(Routes.HOME, Routes.NOW_PLAYING))
        assertEquals(MotionKind.NowPlaying, Motion.kindFor(Routes.NOW_PLAYING, Routes.HOME))
        assertEquals(MotionKind.NowPlaying, Motion.kindFor(Routes.ALBUM, Routes.NOW_PLAYING))
    }

    @Test
    fun `an unknown route falls back to the drill-down, never to nothing`() {
        assertEquals(MotionKind.DrillDown, Motion.kindFor(null, Routes.HOME))
        assertEquals(MotionKind.DrillDown, Motion.kindFor(Routes.HOME, null))
    }

    @Test
    fun `the top-level route set is the five bottom-bar destinations`() {
        assertEquals(
            setOf(Routes.HOME, Routes.SEARCH, Routes.COLLECTION, Routes.HISTORY, Routes.SETTINGS),
            Routes.topLevel,
        )
    }
}
