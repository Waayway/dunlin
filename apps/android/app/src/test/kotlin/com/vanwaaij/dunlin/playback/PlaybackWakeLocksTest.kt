package com.vanwaaij.dunlin.playback

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The wake locks. A leaked wake lock keeps a phone awake until it is rebooted, so
 * "released on everything" is tested harder than "acquired on play".
 */
class PlaybackWakeLocksTest {

    private class FakeCpu : CpuLock {
        var acquisitions = 0
        var releases = 0
        var lastTimeout = 0L
        override var isHeld = false
            private set

        override fun acquire(timeoutMs: Long) {
            acquisitions++
            lastTimeout = timeoutMs
            isHeld = true
        }

        override fun release() {
            if (isHeld) releases++
            isHeld = false
        }
    }

    private class FakeWifi : WifiLock {
        var acquisitions = 0
        var releases = 0
        override var isHeld = false
            private set

        override fun acquire() {
            acquisitions++
            isHeld = true
        }

        override fun release() {
            if (isHeld) releases++
            isHeld = false
        }
    }

    @Test
    fun `playing on wifi takes both locks, with a timeout`() {
        val cpu = FakeCpu()
        val wifi = FakeWifi()
        PlaybackWakeLocks(cpu, wifi).onPlaying(onWifi = true)
        assertTrue(cpu.isHeld)
        assertTrue(wifi.isHeld)
        assertEquals(PlaybackWakeLocks.TIMEOUT_MS, cpu.lastTimeout)
    }

    @Test
    fun `playing on mobile data takes the cpu lock only`() {
        val cpu = FakeCpu()
        val wifi = FakeWifi()
        PlaybackWakeLocks(cpu, wifi).onPlaying(onWifi = false)
        assertTrue(cpu.isHeld)
        assertFalse(wifi.isHeld)
        assertEquals(0, wifi.acquisitions)
    }

    @Test
    fun `walking off wifi mid-track drops the wifi lock`() {
        val cpu = FakeCpu()
        val wifi = FakeWifi()
        val locks = PlaybackWakeLocks(cpu, wifi)
        locks.onPlaying(onWifi = true)
        locks.onPlaying(onWifi = false)
        assertFalse(wifi.isHeld)
        assertTrue(cpu.isHeld)
    }

    @Test
    fun `the wifi lock is never acquired twice`() {
        val cpu = FakeCpu()
        val wifi = FakeWifi()
        val locks = PlaybackWakeLocks(cpu, wifi)
        locks.onPlaying(onWifi = true)
        locks.onPlaying(onWifi = true)
        locks.onPlaying(onWifi = true)
        assertEquals(1, wifi.acquisitions)
    }

    @Test
    fun `pausing releases both`() {
        val cpu = FakeCpu()
        val wifi = FakeWifi()
        val locks = PlaybackWakeLocks(cpu, wifi)
        locks.onPlaying(onWifi = true)
        locks.onStopped(StopReason.UserPaused)
        assertFalse(cpu.isHeld)
        assertFalse(wifi.isHeld)
        assertEquals(1, cpu.releases)
        assertEquals(1, wifi.releases)
    }

    @Test
    fun `stopping twice releases once`() {
        val cpu = FakeCpu()
        val wifi = FakeWifi()
        val locks = PlaybackWakeLocks(cpu, wifi)
        locks.onPlaying(onWifi = true)
        locks.onStopped(StopReason.UserPaused)
        locks.onStopped(StopReason.AudioFocusLost)
        assertEquals(1, cpu.releases)
    }

    @Test
    fun `renewing while playing renews the cpu timeout and takes no second lock`() {
        val cpu = FakeCpu()
        val wifi = FakeWifi()
        val locks = PlaybackWakeLocks(cpu, wifi)
        locks.onPlaying(onWifi = true)
        locks.renew()
        locks.renew()
        assertEquals(3, cpu.acquisitions)
        assertEquals(1, wifi.acquisitions)
        assertTrue(cpu.isHeld)
    }

    @Test
    fun `renewing after a pause does nothing`() {
        val cpu = FakeCpu()
        val wifi = FakeWifi()
        val locks = PlaybackWakeLocks(cpu, wifi)
        locks.onPlaying(onWifi = true)
        locks.onStopped(StopReason.UserPaused)
        locks.renew()
        assertFalse(cpu.isHeld)
        assertFalse(wifi.isHeld)
        assertEquals(1, cpu.acquisitions)
    }

    @Test
    fun `renewal happens well inside the timeout`() {
        assertTrue(PlaybackWakeLocks.RENEW_MS < PlaybackWakeLocks.TIMEOUT_MS / 2)
    }

    @Test
    fun `destroying releases without a playback reason`() {
        val cpu = FakeCpu()
        val wifi = FakeWifi()
        val locks = PlaybackWakeLocks(cpu, wifi)
        locks.onPlaying(onWifi = true)
        locks.onDestroy()
        assertFalse(cpu.isHeld)
        assertFalse(wifi.isHeld)
        locks.renew()
        assertFalse(cpu.isHeld)
    }

    @Test
    fun `the diagnostics lines follow the locks`() {
        val cpu = FakeCpu()
        val wifi = FakeWifi()
        val locks = PlaybackWakeLocks(cpu, wifi)
        assertEquals("not held", locks.describeCpu())
        locks.onPlaying(onWifi = true)
        assertEquals("held", locks.describeCpu())
        assertEquals("held", locks.describeWifi())
        locks.onStopped(StopReason.QueueFinished)
        assertEquals("not held", locks.describeWifi())
    }
}
