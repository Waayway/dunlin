package com.vanwaaij.dunlin.ui.screens.equalizer

import com.vanwaaij.dunlin.domain.EqLimits
import kotlin.math.abs
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The graph's maths, which is the half of a touch graph that can be tested on a host with
 * no display. These are the desktop's own `axis.rs` tests, case for case, so a drift on
 * either side shows up as one of them failing rather than as a curve that looks slightly
 * different on the phone.
 */
class EqAxisTest {

    @Test
    fun `the frequency axis spans its whole range, logarithmically`() {
        assertEquals(0f, EqAxis.hzToFraction(EqLimits.MIN_FREQUENCY_HZ), 1e-6f)
        assertEquals(1f, EqAxis.hzToFraction(EqLimits.MAX_FREQUENCY_HZ), 1e-6f)
        // 100->200 and 1000->2000 are both one octave, so they are the same x distance,
        // which is the whole point of a log axis.
        val lowOctave = EqAxis.hzToFraction(200f) - EqAxis.hzToFraction(100f)
        val highOctave = EqAxis.hzToFraction(2_000f) - EqAxis.hzToFraction(1_000f)
        assertEquals(lowOctave, highOctave, 1e-5f)
    }

    @Test
    fun `the frequency axis is monotonic and round-trips`() {
        var last = -1f
        listOf(20f, 50f, 100f, 440f, 1_000f, 5_000f, 20_000f).forEach { hz ->
            val fraction = EqAxis.hzToFraction(hz)
            assertTrue("$hz Hz did not increase the fraction", fraction > last)
            last = fraction
            assertEquals(hz, EqAxis.fractionToHz(fraction), 0.5f)
        }
    }

    @Test
    fun `the dB axis puts the maximum at the top and the minimum at the bottom`() {
        assertEquals(0f, EqAxis.dbToFraction(EqLimits.MAX_GAIN_DB), 1e-6f)
        assertEquals(1f, EqAxis.dbToFraction(EqLimits.MIN_GAIN_DB), 1e-6f)
        assertEquals(0.5f, EqAxis.dbToFraction(0f), 1e-6f)
        listOf(-15f, -6f, 0f, 3f, 15f).forEach { db ->
            assertEquals(db, EqAxis.fractionToDb(EqAxis.dbToFraction(db)), 1e-4f)
        }
    }

    @Test
    fun `out-of-range inputs are clamped rather than extrapolated`() {
        assertEquals(0f, EqAxis.hzToFraction(1f), 1e-6f)
        assertEquals(1f, EqAxis.hzToFraction(100_000f), 1e-6f)
        assertEquals(0f, EqAxis.dbToFraction(99f), 1e-6f)
        assertEquals(1f, EqAxis.dbToFraction(-99f), 1e-6f)
        assertEquals(EqLimits.MIN_FREQUENCY_HZ, EqAxis.fractionToHz(-1f), 1e-6f)
        assertEquals(EqLimits.MAX_FREQUENCY_HZ, EqAxis.fractionToHz(2f), 1e-6f)
    }

    @Test
    fun `the Q slider spans its whole range and round-trips`() {
        assertEquals(0f, EqAxis.qToFraction(EqLimits.MIN_Q), 1e-6f)
        assertEquals(1f, EqAxis.qToFraction(EqLimits.MAX_Q), 1e-6f)
        listOf(0.1f, 0.5f, 1.41f, 5f, 10f).forEach { q ->
            assertEquals(q, EqAxis.fractionToQ(EqAxis.qToFraction(q)), 1e-3f)
        }
    }

    @Test
    fun `the gain slider runs left to right and snaps to exactly zero near its centre`() {
        assertEquals(0f, EqAxis.gainToSliderFraction(EqLimits.MIN_GAIN_DB), 1e-6f)
        assertEquals(1f, EqAxis.gainToSliderFraction(EqLimits.MAX_GAIN_DB), 1e-6f)
        val centre = EqAxis.gainToSliderFraction(0f)
        assertEquals(0f, EqAxis.fractionToGainSlider(centre + 0.005f), 0f)
        assertEquals(0f, EqAxis.fractionToGainSlider(centre - 0.005f), 0f)
        assertTrue(EqAxis.fractionToGainSlider(centre + 0.05f) != 0f)
        listOf(-15f, -6f, 3f, 15f).forEach { db ->
            assertEquals(db, EqAxis.fractionToGainSlider(EqAxis.gainToSliderFraction(db)), 1e-4f)
        }
    }

    @Test
    fun `the preamp slider covers minus fifteen to plus six and keeps the zero detent`() {
        assertEquals(0f, EqAxis.preampToFraction(EqLimits.PREAMP_MIN_DB), 1e-6f)
        assertEquals(1f, EqAxis.preampToFraction(EqLimits.PREAMP_MAX_DB), 1e-6f)
        // +6 is the ceiling: the pre-amp makes room for a boost, it does not add one.
        assertEquals(1f, EqAxis.preampToFraction(15f), 1e-6f)
        assertEquals(0f, EqAxis.fractionToPreamp(EqAxis.preampToFraction(0f)), 0f)
        assertEquals(-9f, EqAxis.fractionToPreamp(EqAxis.preampToFraction(-9f)), 1e-4f)
    }

    @Test
    fun `the classic Q is about one octave wide and a higher Q is narrower`() {
        assertEquals(1f, EqAxis.qBandwidthOctaves(1.41f), 0.02f)
        assertTrue(EqAxis.qBandwidthOctaves(10f) < EqAxis.qBandwidthOctaves(1f))
        assertTrue(EqAxis.qBandwidthOctaves(1f) < EqAxis.qBandwidthOctaves(0.1f))
        assertEquals(0f, EqAxis.qBandwidthOctaves(0f), 0f)
    }

    @Test
    fun `nearest picks the closest handle within range and nothing outside it`() {
        val handles = listOf(0.1f to 0.5f, 0.5f to 0.5f, 0.9f to 0.5f)
        assertEquals(1, EqAxis.nearest(handles, 0.52f to 0.5f, 0.2f))
        assertEquals(0, EqAxis.nearest(handles, 0f to 0.5f, 0.2f))
        assertNull("a touch in free space is not a handle", EqAxis.nearest(handles, 0.3f to 0.5f, 0.05f))
        assertNull(EqAxis.nearest(emptyList(), 0.5f to 0.5f, 10f))
    }

    @Test
    fun `nearest by x always answers for a non-empty list, which is what curve-grab needs`() {
        val xs = listOf(0.1f, 0.5f, 0.9f)
        assertEquals(1, EqAxis.nearestByX(xs, 0.45f))
        assertEquals(0, EqAxis.nearestByX(xs, 0f))
        assertEquals(2, EqAxis.nearestByX(xs, 1f))
        assertNull(EqAxis.nearestByX(emptyList(), 0.5f))
    }

    @Test
    fun `near curve is true only within the given distance`() {
        assertTrue(EqAxis.nearCurve(0.5f, 0.5f, 0.05f))
        assertTrue(EqAxis.nearCurve(0.52f, 0.5f, 0.05f))
        assertFalse(EqAxis.nearCurve(0.6f, 0.5f, 0.05f))
    }

    @Test
    fun `the drawn curve is read back by interpolating the core's own samples`() {
        // A straight ramp from -15 to +15 dB across the width: the midpoint has to be the
        // 0 dB line, and the ends the axis's own ends.
        val curve = List(11) { -15.0 + it * 3.0 }
        assertEquals(EqAxis.dbToFraction(-15f), EqAxis.curveYFraction(curve, 0f)!!, 1e-5f)
        assertEquals(EqAxis.dbToFraction(15f), EqAxis.curveYFraction(curve, 1f)!!, 1e-5f)
        assertEquals(EqAxis.dbToFraction(0f), EqAxis.curveYFraction(curve, 0.5f)!!, 1e-5f)
        // Between two samples, not on one: -15 and -12 straddle it, so -13.5.
        assertEquals(EqAxis.dbToFraction(-13.5f), EqAxis.curveYFraction(curve, 0.05f)!!, 1e-5f)
    }

    @Test
    fun `an empty or single-sample curve cannot be read off the graph`() {
        assertNull(EqAxis.curveYFraction(emptyList(), 0.5f))
        assertEquals(EqAxis.dbToFraction(3f), EqAxis.curveYFraction(listOf(3.0), 0.7f)!!, 1e-5f)
    }

    @Test
    fun `the gridlines are inside the axes they are drawn on`() {
        EqAxis.GRIDLINES_HZ.forEach { hz ->
            val fraction = EqAxis.hzToFraction(hz)
            assertTrue("$hz Hz is off the axis", fraction > 0f && fraction < 1f)
        }
        EqAxis.GRIDLINES_DB.forEach { db ->
            assertTrue("$db dB is off the axis", abs(db) <= EqLimits.MAX_GAIN_DB)
        }
    }
}
