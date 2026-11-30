package com.vanwaaij.dunlin.playback

/**
 * The two platform locks [PlaybackWakeLocks] holds, behind interfaces so the state machine
 * can be tested with fakes. Neither can be constructed on this build host.
 */
interface CpuLock {

    /** `PowerManager.WakeLock.acquire(timeoutMs)`. Re-acquiring renews the timeout. */
    fun acquire(timeoutMs: Long)

    fun release()

    val isHeld: Boolean
}

/** `WifiManager.WifiLock`, which has no timeout of its own. */
interface WifiLock {

    fun acquire()

    fun release()

    val isHeld: Boolean
}
