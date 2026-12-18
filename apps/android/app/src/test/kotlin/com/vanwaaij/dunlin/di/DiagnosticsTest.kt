package com.vanwaaij.dunlin.di

import com.vanwaaij.dunlin.audio.AudioSinkReport
import com.vanwaaij.dunlin.audio.PcmEncoding
import com.vanwaaij.dunlin.audio.PcmFormat
import com.vanwaaij.dunlin.backend.BackendChoice
import com.vanwaaij.dunlin.domain.NetworkStats
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

/**
 * The buffering line (D17/phase 22a): the one place the network-stall counter and the
 * audio sink's underrun counter are shown side by side, so a drive answers which of the
 * two caused a stutter.
 */
class DiagnosticsTest {

    @Before
    @After
    fun resetAudioCounters() {
        AudioSinkReport.reset()
    }

    private fun diagnostics(network: NetworkStats) = Diagnostics.of(
        requested = BackendChoice.Fake,
        active = BackendChoice.Fake,
        network = network,
    )

    @Test
    fun `no stalls and no underruns reads as all zero`() {
        val line = diagnostics(NetworkStats(stalls = 0, waitedMs = 0)).buffering
        assertEquals("Network: 0 stall(s), 0.0 s waited; Audio: 0 underrun(s)", line)
    }

    @Test
    fun `stalls and their waited time round to one decimal second`() {
        val line = diagnostics(NetworkStats(stalls = 3, waitedMs = 11_200)).buffering
        assertEquals("Network: 3 stall(s), 11.2 s waited; Audio: 0 underrun(s)", line)
    }

    @Test
    fun `the audio half reads the sink reports own underrun count`() {
        AudioSinkReport.opened(PcmFormat(44_100, 2, PcmEncoding.Float), bufferBytes = 1_024)
        AudioSinkReport.wrote(offered = 10, accepted = 10, underrunCount = 2)

        val line = diagnostics(NetworkStats(stalls = 0, waitedMs = 0)).buffering
        assertTrue(line, line.endsWith("Audio: 2 underrun(s)"))
    }

    @Test
    fun `the buffering line is part of the copyable diagnostics text`() {
        val text = diagnostics(NetworkStats(stalls = 1, waitedMs = 500)).asText()
        assertTrue(
            text,
            text.contains("buffering:     Network: 1 stall(s), 0.5 s waited; Audio: 0 underrun(s)"),
        )
    }
}
