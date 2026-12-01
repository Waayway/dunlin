package com.vanwaaij.dunlin.ui.player

import com.vanwaaij.dunlin.ui.motion.Motion
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * What a released drag decides. The three cases that matter are the three a phone makes
 * obvious and a build host cannot: a flick that travelled almost nothing, a slow drag past
 * the mark, and a slow drag that stopped short.
 */
class SheetSettleTest {

    private fun commits(travelled: Float, velocity: Float, limit: Float = 200f) =
        SheetSettle.commits(
            travelled = travelled,
            limit = limit,
            velocity = velocity,
            fraction = Motion.Sheet.OPEN_FRACTION,
            flickVelocity = 1000f,
        )

    @Test
    fun `a flick commits however short it was`() {
        assertTrue(commits(travelled = 4f, velocity = 2000f))
    }

    @Test
    fun `a flick the other way puts it back, even from almost the whole way there`() {
        assertFalse(commits(travelled = 195f, velocity = -2000f))
    }

    @Test
    fun `a slow drag past the fraction commits`() {
        assertTrue(commits(travelled = 120f, velocity = 0f))
        assertTrue(commits(travelled = 100f, velocity = 0f))
    }

    @Test
    fun `a slow drag that stopped short does not`() {
        assertFalse(commits(travelled = 99f, velocity = 0f))
        assertFalse(commits(travelled = 0f, velocity = 0f))
    }

    @Test
    fun `a velocity under the flick threshold is ignored and the distance decides`() {
        assertFalse(commits(travelled = 20f, velocity = 999f))
        assertTrue(commits(travelled = 180f, velocity = -999f))
    }

    @Test
    fun `an unmeasured container never commits`() {
        assertFalse(commits(travelled = 500f, velocity = 0f, limit = 0f))
    }

    @Test
    fun `the two journeys have sane thresholds`() {
        // Opening is a short lift, so it asks for half of it; dismissing is the whole
        // screen, so a quarter is already a long way with a finger.
        assertTrue(Motion.Sheet.OPEN_FRACTION > Motion.Sheet.DISMISS_FRACTION)
        assertTrue(Motion.Sheet.LIFT_RESISTANCE in 0.1f..1f)
        assertTrue(Motion.Sheet.DIM_MAX < 1f)
    }
}
