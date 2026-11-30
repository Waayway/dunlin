package com.vanwaaij.dunlin.perf

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/**
 * The frame aggregation, on the JVM. Nothing here needs a device: [FrameStats] takes the
 * frame timestamps it is given, which is also how the real JankStats listener feeds it.
 */
class FrameStatsTest {

    private val ms = 1_000_000L
    private val second = 1_000L * ms

    @Test
    fun `counts frames and janky frames per route`() {
        val stats = FrameStats()
        stats.record("home", 0, 6 * ms, isJank = false)
        stats.record("home", 16 * ms, 40 * ms, isJank = true)
        stats.record("search", 32 * ms, 7 * ms, isJank = false)

        assertEquals(2L, stats.forRoute("home")?.frames)
        assertEquals(1L, stats.forRoute("home")?.jankyFrames)
        assertEquals(1L, stats.forRoute("search")?.frames)
        assertEquals(0L, stats.forRoute("search")?.jankyFrames)
    }

    @Test
    fun `keeps the worst frame per route, not the last`() {
        val stats = FrameStats()
        stats.record("album", 0, 48 * ms, isJank = true)
        stats.record("album", 16 * ms, 5 * ms, isJank = false)

        assertEquals(48 * ms, stats.forRoute("album")?.worstFrameNanos)
        assertEquals("album", stats.worst()?.route)
    }

    @Test
    fun `nothing is logged until the report interval has passed`() {
        val stats = FrameStats(reportEveryNanos = 2 * second)
        assertNull(stats.record("home", 0, 6 * ms, isJank = false))
        assertNull(stats.record("home", second, 6 * ms, isJank = false))

        val line = stats.record("home", 3 * second, 6 * ms, isJank = false)
        assertEquals("home: 3 frames, 0 janky (0%), worst 6.0 ms", line)
    }

    @Test
    fun `leaving a route flushes that route's summary at once`() {
        val stats = FrameStats(reportEveryNanos = 2 * second)
        stats.record("home", 0, 6 * ms, isJank = false)
        stats.record("home", 16 * ms, 33 * ms, isJank = true)

        val line = stats.record("album/1", 32 * ms, 6 * ms, isJank = false)
        assertEquals("home: 2 frames, 1 janky (50%), worst 33.0 ms", line)
    }

    @Test
    fun `the janky percentage is whole and never divides by zero`() {
        assertEquals(0, RouteFrames("home").jankyPercent)
        assertEquals(
            33,
            RouteFrames("home", frames = 3, jankyFrames = 1).jankyPercent,
        )
    }

    @Test
    fun `milliseconds are formatted with one decimal and no locale`() {
        assertEquals("0.0", RouteFrames.millis(0))
        assertEquals("16.6", RouteFrames.millis(16_666_666))
        assertEquals("120.5", RouteFrames.millis(120_500_000))
    }

    @Test
    fun `reset clears the tallies and the report clock`() {
        val stats = FrameStats(reportEveryNanos = 2 * second)
        stats.record("home", 0, 6 * ms, isJank = false)
        stats.reset()

        assertEquals(emptyList<RouteFrames>(), stats.all())
        assertNull(stats.record("home", 10 * second, 6 * ms, isJank = false))
    }
}
