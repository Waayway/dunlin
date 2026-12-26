package com.vanwaaij.dunlin.audio

import android.media.AudioFormat
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The bug this guards: `(1 shl channels) - 1` used to go straight into the *positional*
 * mask APIs. For 6 channels that is `0x3F`, which includes `CHANNEL_OUT_DEFAULT` (`0x1`)
 * and the unused bit `0x2` rather than the back-left/back-right bits a real 5.1 layout
 * needs — `AudioTrack` answers `ERROR_BAD_VALUE` for it. The `AudioFormat.CHANNEL_OUT_*`
 * constants are `static final int`s, inlined at compile time, so this test touches no
 * Android framework method.
 */
class ChannelMaskTest {

    @Test
    fun `mono and stereo use the named positional masks`() {
        assertEquals(ChannelMask.Positional(AudioFormat.CHANNEL_OUT_MONO), ChannelMask.forChannelCount(1))
        assertEquals(ChannelMask.Positional(AudioFormat.CHANNEL_OUT_STEREO), ChannelMask.forChannelCount(2))
    }

    @Test
    fun `more than two channels uses an index mask, not a positional one`() {
        val mask = ChannelMask.forChannelCount(6)
        assertTrue(mask is ChannelMask.Index)
        assertEquals(0x3F, mask.mask)
    }

    @Test
    fun `an index mask never collides with CHANNEL_OUT_DEFAULT`() {
        // CHANNEL_OUT_DEFAULT is bit 0 in the *positional* space; an index mask's bit 0
        // means "channel 0 of the stream" and is correct to set for every channel count.
        val mask = ChannelMask.forChannelCount(8)
        assertEquals(0xFF, mask.mask)
    }

    @Test
    fun `the index mask has exactly one bit per channel`() {
        for (channels in 3..8) {
            val mask = ChannelMask.forChannelCount(channels) as ChannelMask.Index
            assertEquals(channels, Integer.bitCount(mask.mask))
        }
    }
}
