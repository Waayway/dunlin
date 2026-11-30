package com.vanwaaij.dunlin.domain

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class SleepTimerCountdownTest {

    @Test
    fun `the menu has the desktop's seven options in order`() {
        assertEquals(
            listOf("Off", "5 minutes", "15 minutes", "30 minutes", "45 minutes", "60 minutes", "End of track"),
            SleepTimer.options.map { it.label },
        )
    }

    @Test
    fun `off never stops and has no remaining time`() {
        assertNull(SleepTimerCountdown.remainingMs(SleepTimer.Off, 10_000))
        assertFalse(SleepTimerCountdown.shouldStop(SleepTimer.Off, 10_000, trackEnded = true))
        assertNull(SleepTimerCountdown.display(SleepTimer.Off, 0))
    }

    @Test
    fun `a 30 minute timer counts down and stops exactly at the boundary`() {
        val timer = SleepTimer.After(30)
        assertEquals(30 * 60_000L, SleepTimerCountdown.remainingMs(timer, 0))
        assertEquals(60_000L, SleepTimerCountdown.remainingMs(timer, 29 * 60_000))
        assertFalse(SleepTimerCountdown.shouldStop(timer, 30 * 60_000 - 1, trackEnded = false))
        assertTrue(SleepTimerCountdown.shouldStop(timer, 30 * 60_000, trackEnded = false))
    }

    @Test
    fun `remaining never goes below zero`() {
        assertEquals(0L, SleepTimerCountdown.remainingMs(SleepTimer.After(5), 10 * 60_000))
    }

    @Test
    fun `end of track stops only when the track ends`() {
        assertFalse(SleepTimerCountdown.shouldStop(SleepTimer.EndOfTrack, 999_999, trackEnded = false))
        assertTrue(SleepTimerCountdown.shouldStop(SleepTimer.EndOfTrack, 0, trackEnded = true))
        assertNull(SleepTimerCountdown.remainingMs(SleepTimer.EndOfTrack, 0))
        assertEquals("End of track", SleepTimerCountdown.display(SleepTimer.EndOfTrack, 0))
    }

    @Test
    fun `the countdown is shown as minutes and seconds`() {
        assertEquals("5:00", SleepTimerCountdown.display(SleepTimer.After(5), 0))
        assertEquals("4:00", SleepTimerCountdown.display(SleepTimer.After(5), 60_000))
        assertEquals("0:01", SleepTimerCountdown.display(SleepTimer.After(5), 5 * 60_000 - 1))
        assertEquals("0:00", SleepTimerCountdown.display(SleepTimer.After(5), 5 * 60_000))
    }
}
