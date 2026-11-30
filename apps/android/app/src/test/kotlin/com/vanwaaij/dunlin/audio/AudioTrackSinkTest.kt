package com.vanwaaij.dunlin.audio

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import uniffi.dunlin_ffi.SinkException

/**
 * The sink's logic, against [FakePcmOutput]. Nothing here needs a phone, a sound card or
 * the native library: that is the point of the [PcmOutput] seam.
 */
class AudioTrackSinkTest {

    private lateinit var output: FakePcmOutput
    private var now = 0L

    private fun sink(out: FakePcmOutput = output, log: (String) -> Unit = {}) =
        AudioTrackSink(newOutput = { out }, log = log, nowNanos = { now })

    @Before
    fun setUp() {
        output = FakePcmOutput()
        now = 0
        AudioSinkReport.reset()
    }

    @Test
    fun `float PCM is the first choice`() {
        sink().open(44_100u, 2u)

        assertEquals(PcmEncoding.Float, output.openedFormat?.encoding)
        assertEquals(44_100, output.openedFormat?.sampleRate)
        assertEquals(2, output.openedFormat?.channels)
    }

    @Test
    fun `a device that refuses float gets 16-bit, and the samples are converted`() {
        val only16 = FakePcmOutput(supports = setOf(PcmEncoding.Pcm16))
        val lines = mutableListOf<String>()
        val sink = sink(only16) { lines += it }

        sink.open(48_000u, 2u)
        sink.write(listOf(0f, 1f, -1f, 0.5f))

        assertEquals(PcmEncoding.Pcm16, only16.openedFormat?.encoding)
        assertEquals(listOf<Short>(0, 32_767, -32_767, 16_384), only16.shortsWritten)
        assertTrue(lines.any { it.contains("float PCM refused") })
    }

    @Test
    fun `a sample beyond full scale is clamped, not wrapped`() {
        val only16 = FakePcmOutput(supports = setOf(PcmEncoding.Pcm16))
        val sink = sink(only16)

        sink.open(48_000u, 1u)
        sink.write(listOf(1.5f, -1.5f))

        assertEquals(listOf<Short>(32_767, -32_767), only16.shortsWritten)
    }

    @Test
    fun `a device that refuses every format is a NoDevice error, not a crash`() {
        val nothing = FakePcmOutput(supports = emptySet())

        val error = runCatching { sink(nothing).open(44_100u, 2u) }.exceptionOrNull()

        assertTrue(error is SinkException.NoDevice)
        assertTrue(error!!.message!!.contains("44100"))
    }

    @Test
    fun `the buffer is at least the device minimum and no more than the seek ceiling`() {
        val big = FakePcmOutput(minBufferBytes = 1_000_000)
        sink(big).open(44_100u, 2u)
        val format = PcmFormat(44_100, 2, PcmEncoding.Float)

        // The device's floor wins over our ceiling: a smaller buffer is not a buffer.
        assertEquals(1_000_000, big.openedBytes)

        sink().open(44_100u, 2u)
        val ms = AudioBuffering.bufferMs(output.openedBytes, format)
        assertTrue("$ms ms", ms in AudioBuffering.MIN_MS..AudioBuffering.MAX_MS)
        assertTrue(output.openedBytes >= 4_096)
    }

    @Test
    fun `playback starts only once the pre-buffer is in`() {
        val sink = sink()
        sink.open(44_100u, 2u)
        val prebuffer = AudioBuffering.prebufferFrames(output.openedBytes, PcmFormat(44_100, 2, PcmEncoding.Float))

        sink.write(List(64) { 0f })
        assertEquals(0, output.starts)

        sink.write(List((prebuffer.toInt() * 2) + 2) { 0f })
        assertEquals(1, output.starts)

        // ... and not again on every later write.
        sink.write(List(64) { 0f })
        assertEquals(1, output.starts)
    }

    @Test
    fun `a whole offer is handed over in chunks`() {
        val sink = sink()
        sink.open(44_100u, 2u)

        val accepted = sink.write(List(8_000) { 0.25f })

        assertEquals(8_000u, accepted)
        assertEquals(8_000, output.floatsWritten.size)
        assertTrue("one write per 20 ms chunk", output.writeCalls > 1)
    }

    @Test
    fun `a full device accepts what it can and that is not an error`() {
        output.acceptPerWrite = 100
        val sink = sink()
        sink.open(44_100u, 2u)

        val accepted = sink.write(List(4_000) { 0f })

        assertEquals(100u, accepted)
        assertEquals(100, output.floatsWritten.size)
        assertTrue(
            "back-pressure is not a failure",
            !AudioSinkReport.describe().contains("last error"),
        )
    }

    @Test
    fun `a device that takes nothing returns zero`() {
        output.acceptPerWrite = 0
        val sink = sink()
        sink.open(44_100u, 2u)

        assertEquals(0u, sink.write(List(512) { 0f }))
        assertEquals(0, output.starts)
    }

    @Test
    fun `one write never spends longer than its budget`() {
        val sink = AudioTrackSink(newOutput = { output }, nowNanos = { now += 15_000_000; now })
        sink.open(44_100u, 2u)

        // Every chunk "takes" 15 ms, so the 40 ms budget stops the loop early rather than
        // holding the engine's thread for the whole offer.
        val accepted = sink.write(List(44_100 * 2) { 0f })

        assertTrue("accepted $accepted", accepted.toInt() in 1 until 44_100 * 2)
    }

    @Test
    fun `an AudioTrack exception becomes a typed SinkException`() {
        output.throwFrom = "write"
        val sink = sink()
        sink.open(44_100u, 2u)

        val error = runCatching { sink.write(listOf(0f, 0f)) }.exceptionOrNull()

        assertTrue(error is SinkException.Device)
        assertTrue(error!!.message!!.contains("IllegalStateException"))
        assertTrue(AudioSinkReport.describe().contains("IllegalStateException"))
    }

    @Test
    fun `a write before open is refused and does not throw into native code`() {
        val error = runCatching { sink().write(listOf(0f)) }.exceptionOrNull()

        assertTrue(error is SinkException.Device)
        assertEquals("write before open", (error as SinkException).message)
    }

    @Test
    fun `latency is what has been written but not yet played`() {
        val sink = sink()
        sink.open(48_000u, 2u)
        sink.write(List(48_000 * 2) { 0f }) // 48 000 frames handed over
        output.played = 45_600 // all but 2 400 frames have come out

        assertEquals(50u, sink.latencyMs())
    }

    @Test
    fun `without a timestamp the latency falls back and stays sane`() {
        val sink = sink()
        sink.open(48_000u, 2u)
        output.played = null

        // Early in a track the fallback is what has been written, not a whole buffer.
        sink.write(List(480 * 2) { 0f }) // 10 ms
        assertEquals(10u, sink.latencyMs())

        sink.write(List(48_000 * 2) { 0f })
        val bufferMs = AudioBuffering.bufferMs(output.openedBytes, PcmFormat(48_000, 2, PcmEncoding.Float))
        assertEquals(bufferMs.toUInt(), sink.latencyMs())
    }

    @Test
    fun `a throwing timestamp is absorbed as a fallback, never thrown`() {
        val sink = sink()
        sink.open(48_000u, 2u)
        sink.write(List(480 * 2) { 0f })
        output.throwFrom = "timestamp"

        assertEquals(10u, sink.latencyMs())
        assertTrue(AudioSinkReport.describe().contains("getTimestamp"))
    }

    @Test
    fun `latency before open is zero`() {
        assertEquals(0u, sink().latencyMs())
    }

    @Test
    fun `reopening at a new format releases the old track first`() {
        val sink = sink()
        sink.open(44_100u, 2u)
        sink.open(96_000u, 2u)

        assertEquals(2, output.opens)
        assertEquals(1, output.releases)
        assertEquals(96_000, output.openedFormat?.sampleRate)
    }

    @Test
    fun `release is idempotent and survives a throwing device`() {
        val sink = sink()
        sink.open(44_100u, 2u)
        output.throwFrom = "release"

        sink.release()
        sink.release() // a sink that never opened, which the engine is allowed to do

        assertTrue(AudioSinkReport.describe().contains("release:"))
    }

    @Test
    fun `the report carries the format, the underruns and nothing else`() {
        output.underruns = 7
        val sink = sink()
        sink.open(44_100u, 2u)
        sink.write(List(256) { 0f })

        val text = AudioSinkReport.describe()
        assertNotNull(text)
        assertTrue(text, text.contains("44100 Hz, 2 ch, float"))
        assertTrue(text, text.contains("7 underrun(s)"))
        assertTrue(text, text.contains("1 open(s)"))
        assertTrue("no title, no url, no id", !text.contains("http"))
    }
}
