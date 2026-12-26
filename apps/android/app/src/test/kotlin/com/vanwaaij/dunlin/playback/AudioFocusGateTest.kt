package com.vanwaaij.dunlin.playback

import org.junit.Assert.assertEquals
import org.junit.Test

/**
 * The bug this guards: before this phase, only the resume path ever called
 * `PlaybackEnvironment.requestAudioFocus()`, so playback started from the UI or Android
 * Auto's browse tree never ducked or paused for another app. [AudioFocusGate] is what
 * `PlaybackService` now runs for every transition of `Backend.playerState`.
 */
class AudioFocusGateTest {

    private class FakeEnvironment(private val granted: Boolean = true) : PlaybackEnvironment {
        var requests = 0
        var abandons = 0
        override fun requestAudioFocus(): Boolean {
            requests++
            return granted
        }
        override fun abandonAudioFocus() {
            abandons++
        }
        override fun isInCall() = false
    }

    @Test
    fun `the first transition to playing requests focus`() {
        val environment = FakeEnvironment()
        var paused = 0
        val gate = AudioFocusGate(environment, pause = { paused++ })

        gate.onNeed(SessionNeed.Playing)

        assertEquals(1, environment.requests)
        assertEquals(0, paused)
    }

    @Test
    fun `staying in playing does not re-request focus`() {
        val environment = FakeEnvironment()
        val gate = AudioFocusGate(environment, pause = {})

        gate.onNeed(SessionNeed.Playing)
        gate.onNeed(SessionNeed.Playing)
        gate.onNeed(SessionNeed.Playing)

        assertEquals(1, environment.requests)
    }

    @Test
    fun `a refused request pauses`() {
        val environment = FakeEnvironment(granted = false)
        var paused = 0
        val gate = AudioFocusGate(environment, pause = { paused++ })

        gate.onNeed(SessionNeed.Playing)

        assertEquals(1, environment.requests)
        assertEquals(1, paused)
    }

    @Test
    fun `going to nothing abandons focus`() {
        val environment = FakeEnvironment()
        val gate = AudioFocusGate(environment, pause = {})

        gate.onNeed(SessionNeed.Playing)
        gate.onNeed(SessionNeed.Nothing)

        assertEquals(1, environment.abandons)
    }

    @Test
    fun `holding neither requests nor abandons`() {
        val environment = FakeEnvironment()
        val gate = AudioFocusGate(environment, pause = {})

        gate.onNeed(SessionNeed.Playing)
        gate.onNeed(SessionNeed.Holding)

        assertEquals(1, environment.requests)
        assertEquals(0, environment.abandons)
    }

    @Test
    fun `playing again after nothing re-requests focus`() {
        val environment = FakeEnvironment()
        val gate = AudioFocusGate(environment, pause = {})

        gate.onNeed(SessionNeed.Playing)
        gate.onNeed(SessionNeed.Nothing)
        gate.onNeed(SessionNeed.Playing)

        assertEquals(2, environment.requests)
        assertEquals(1, environment.abandons)
    }

    @Test
    fun `going straight to nothing still tells the environment to abandon`() {
        val environment = FakeEnvironment()
        val gate = AudioFocusGate(environment, pause = {})

        gate.onNeed(SessionNeed.Holding)
        gate.onNeed(SessionNeed.Nothing)

        assertEquals(0, environment.requests)
        assertEquals(1, environment.abandons)
    }
}
