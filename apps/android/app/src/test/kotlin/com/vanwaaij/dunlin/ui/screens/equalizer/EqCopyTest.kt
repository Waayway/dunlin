package com.vanwaaij.dunlin.ui.screens.equalizer

import com.vanwaaij.dunlin.domain.BandKind
import com.vanwaaij.dunlin.domain.OutputInfo
import com.vanwaaij.dunlin.domain.OutputKind
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** The sentences and the number formats, including the branch that is a warning. */
class EqCopyTest {

    @Test
    fun `a frequency reads the way a listener says it`() {
        assertEquals("20.0 Hz", EqCopy.hz(20f))
        assertEquals("100 Hz", EqCopy.hz(100f))
        assertEquals("440 Hz", EqCopy.hz(440f))
        assertEquals("1.0 kHz", EqCopy.hz(1_000f))
        assertEquals("2.5 kHz", EqCopy.hz(2_500f))
        assertEquals("16 kHz", EqCopy.hz(16_000f))
        assertEquals("20 kHz", EqCopy.hz(20_000f))
    }

    @Test
    fun `a gain is always signed, and zero has no sign at all`() {
        assertEquals("0.0 dB", EqCopy.db(0f))
        assertEquals("0.0 dB", EqCopy.db(-0.0f))
        assertEquals("+6.0 dB", EqCopy.db(6f))
        assertEquals("-7.5 dB", EqCopy.db(-7.5f))
    }

    @Test
    fun `a cutoff's gain row says which kind is ignoring it`() {
        assertEquals("Gain", EqCopy.gainLabel(BandKind.Peak))
        assertEquals("Gain", EqCopy.gainLabel(BandKind.LowShelf))
        assertEquals("Gain (ignored by Low-pass)", EqCopy.gainLabel(BandKind.LowPass))
        assertEquals("Gain (ignored by High-pass)", EqCopy.gainLabel(BandKind.HighPass))
    }

    @Test
    fun `with nothing boosting, the pre-amp hint explains the control and warns of nothing`() {
        val (text, warning) = EqCopy.preampHint(peakBoostDb = 0.0, preampDb = 0f, autoHeadroom = false)
        assertFalse(warning)
        assertTrue(text.startsWith("Applied before the bands."))
    }

    @Test
    fun `automatic headroom on turns the boost hint into a clip warning`() {
        val (text, warning) = EqCopy.preampHint(peakBoostDb = 6.0, preampDb = 2f, autoHeadroom = true)
        assertTrue("it is the warning that is red, phase 13's whole point", warning)
        assertTrue(text.contains("boost by up to 6.0 dB"))
        assertTrue(text.contains("reaches +8.0 dB"))
        assertTrue(text.endsWith("May clip: lower the preamp."))
    }

    @Test
    fun `automatic headroom off says the limiter catches it, and is not a warning`() {
        val (text, warning) = EqCopy.preampHint(peakBoostDb = 6.0, preampDb = 0f, autoHeadroom = false)
        assertFalse("the limiter is doing the catching, not the owner", warning)
        assertTrue(text.endsWith("Peaks above full scale will be limited."))
    }

    @Test
    fun `the preset hint changes when the equalizer is bypassed`() {
        assertTrue(EqCopy.presetHint(isFlat = true).contains("bypassed"))
        assertTrue(EqCopy.presetHint(isFlat = false).contains("Drag a point"))
    }

    @Test
    fun `the output line names the output and its kind, or says it is unknown`() {
        val car = OutputInfo("bluetooth:VW", "VW Discover Media", OutputKind.Bluetooth)
        assertEquals("Output: VW Discover Media (Bluetooth)", EqCopy.outputLine(car))
        assertEquals("Output: not known yet", EqCopy.outputLine(null))
        assertEquals("Use a separate EQ for VW Discover Media", EqCopy.separateEqButton(car))
        assertEquals("Use the default EQ for VW Discover Media", EqCopy.defaultEqButton(car))
        assertTrue(EqCopy.overriddenNote(car).startsWith("VW Discover Media has its own EQ"))
    }
}
