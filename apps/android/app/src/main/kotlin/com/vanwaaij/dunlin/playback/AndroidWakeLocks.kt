package com.vanwaaij.dunlin.playback

import android.content.Context
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import android.net.wifi.WifiManager
import android.os.Build
import android.os.PowerManager

/**
 * The real [CpuLock] and [WifiLock], and the one question they need answered
 * ([onWifi]). Nothing here has ever run: it is the platform half of
 * [PlaybackWakeLocks], which is the half with the tests.
 */
object AndroidWakeLocks {

    /**
     * The wake-lock tag. Android shows it in `dumpsys power`, so it names the app and the
     * reason rather than being a class name nobody outside this project can read.
     */
    const val CPU_TAG: String = "dunlin:playback"

    /** The Wi-Fi lock's tag, same reasoning. */
    const val WIFI_TAG: String = "dunlin:streaming"

    fun cpuLock(context: Context): CpuLock {
        val power = context.getSystemService(Context.POWER_SERVICE) as PowerManager
        // Not reference-counted: `acquire(timeout)` on an already-held lock must *renew*
        // the timeout rather than stack a second acquisition that a single release would
        // leave behind. That is the whole renewal scheme in PlaybackWakeLocks.
        val lock = power.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, CPU_TAG)
            .apply { setReferenceCounted(false) }
        return object : CpuLock {
            override fun acquire(timeoutMs: Long) = lock.acquire(timeoutMs)

            override fun release() {
                if (lock.isHeld) lock.release()
            }

            override val isHeld: Boolean get() = lock.isHeld
        }
    }

    fun wifiLock(context: Context): WifiLock {
        val wifi = context.applicationContext.getSystemService(Context.WIFI_SERVICE) as WifiManager
        // WIFI_MODE_FULL_LOW_LATENCY on API 29+: the mode made for exactly this — a
        // continuous stream that must not wait for the radio to come back up — and the only
        // one that is not deprecated. WIFI_MODE_FULL_HIGH_PERF is the pre-29 equivalent;
        // WIFI_MODE_FULL itself has been a no-op since API 29.
        val mode = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            WifiManager.WIFI_MODE_FULL_LOW_LATENCY
        } else {
            @Suppress("DEPRECATION")
            WifiManager.WIFI_MODE_FULL_HIGH_PERF
        }
        val lock = wifi.createWifiLock(mode, WIFI_TAG).apply { setReferenceCounted(false) }
        return object : WifiLock {
            override fun acquire() = lock.acquire()

            override fun release() {
                if (lock.isHeld) lock.release()
            }

            override val isHeld: Boolean get() = lock.isHeld
        }
    }

    /**
     * Whether the active network is Wi-Fi. False for mobile data, for no network, and when
     * the answer cannot be had — a Wi-Fi lock on a mobile connection does nothing but it is
     * still a lock, so the honest default is not to take it.
     */
    fun onWifi(context: Context): Boolean {
        val manager = context.getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager
            ?: return false
        val network = manager.activeNetwork ?: return false
        val capabilities = manager.getNetworkCapabilities(network) ?: return false
        return capabilities.hasTransport(NetworkCapabilities.TRANSPORT_WIFI)
    }
}
