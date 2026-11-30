package com.vanwaaij.dunlin.playback

/**
 * Keeps the CPU and the Wi-Fi radio awake while, and only while, music is playing.
 *
 * A foreground service stops Android from freezing the *process*; it does not stop the
 * device from sleeping. Dunlin's engine streams over HTTPS and decodes on its own threads,
 * and both of those stop on a phone that has gone into deep doze with the screen off —
 * which is exactly the two-minutes-after-locking case in the owner's checklist. So:
 *
 * - a **`PARTIAL_WAKE_LOCK`** while playing: the CPU keeps running, the screen stays off.
 * - a **`WifiLock`** while playing over Wi-Fi: the radio is not powered down between
 *   buffer fills. Not taken on mobile data, where it does nothing and the modem has its
 *   own rules.
 *
 * **Why a timeout, and why renew it.** A wake lock taken with no timeout and leaked by a
 * crash keeps a phone awake until it is rebooted; that is the worst bug an app like this
 * can have. So the lock is taken for [TIMEOUT_MS] and re-acquired every [RENEW_MS] while
 * playback continues (re-acquiring the same `WakeLock` renews its timeout rather than
 * nesting, because it is built non-reference-counted). If the renewal loop dies with the
 * process, the lock expires by itself inside [TIMEOUT_MS].
 *
 * Every decision is here and none of it touches Android: `PlaybackWakeLocksTest` drives it
 * through acquire-on-play, release-on-pause, no-double-acquire, renew-before-timeout and
 * release-on-destroy with fakes.
 */
class PlaybackWakeLocks(
    private val cpu: CpuLock,
    private val wifi: WifiLock,
    private val log: (String) -> Unit = {},
) {

    private var held = false

    /** Whether the last [onPlaying] was over Wi-Fi; what [renew] re-takes. */
    private var wifiWanted = false

    /**
     * Playback is running. [onWifi] decides whether the Wi-Fi lock is taken too.
     *
     * Idempotent in the sense that matters: the CPU lock is renewed (which is what a
     * repeated call should do) but neither lock is acquired twice.
     */
    fun onPlaying(onWifi: Boolean) {
        val first = !held
        held = true
        wifiWanted = onWifi
        cpu.acquire(TIMEOUT_MS)
        if (onWifi && !wifi.isHeld) wifi.acquire()
        if (!onWifi && wifi.isHeld) wifi.release()
        if (first) log("wake locks: held (cpu${if (onWifi) " + wifi" else ""})")
    }

    /** Playback stopped, for whatever reason. Both locks go, every time. */
    fun onStopped(reason: StopReason) {
        if (!held && !cpu.isHeld && !wifi.isHeld) return
        held = false
        wifiWanted = false
        cpu.release()
        wifi.release()
        log("wake locks: released (${reason.description})")
    }

    /**
     * The renewal tick. Does nothing when nothing is held, so a timer that outlives a pause
     * cannot resurrect a lock.
     */
    fun renew() {
        if (!held) return
        cpu.acquire(TIMEOUT_MS)
        if (wifiWanted && !wifi.isHeld) wifi.acquire()
    }

    /** Service teardown. Releases without claiming a playback reason. */
    fun onDestroy() {
        held = false
        wifiWanted = false
        cpu.release()
        wifi.release()
    }

    /** The two Diagnostics lines, as one string each. */
    fun describeCpu(): String = if (cpu.isHeld) "held" else "not held"

    fun describeWifi(): String = if (wifi.isHeld) "held" else "not held"

    companion object {
        /**
         * How long one acquisition lasts. Ten minutes is far longer than the renewal
         * interval, so a missed tick is not a dropout, and far shorter than a night, so a
         * leak costs battery for ten minutes and not until morning.
         */
        const val TIMEOUT_MS: Long = 10 * 60 * 1000L

        /** Comfortably inside [TIMEOUT_MS]; a renewal is one cheap binder call. */
        const val RENEW_MS: Long = 4 * 60 * 1000L
    }
}
