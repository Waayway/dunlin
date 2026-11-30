package com.vanwaaij.dunlin.notify

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.PowerManager
import android.provider.Settings
import android.util.Log
import com.vanwaaij.dunlin.playback.ServiceLog

/**
 * The two system screens Settings links to, and the one battery question Diagnostics asks.
 *
 * **`ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS`, never
 * `ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS`.** The request variant asks the system to
 * show a yes/no dialog exempting this app, needs the
 * `REQUEST_IGNORE_BATTERY_OPTIMIZATIONS` permission, and is a Play Store policy violation
 * for anything but a narrow set of app types. The *list* variant opens the system screen
 * where the user can decide for themselves, needs no permission, and is what an app that
 * merely wants to explain itself should use. This app opens the list and explains; it never
 * asks.
 *
 * Nothing here nags: both links live in Settings and are reached only by going there.
 */
object SystemSettingsLinks {

    /**
     * Whether this app is exempt from battery optimisation — i.e. whether an aggressive
     * OEM power manager is allowed to freeze it in the background.
     *
     * Most phones answer `false` and that is normal and fine: a `mediaPlayback` foreground
     * service with a wake lock is meant to survive without an exemption. It matters on the
     * handful of manufacturers whose own killer ignores that, which is why this is a line
     * in Diagnostics rather than a prompt.
     */
    fun ignoringBatteryOptimisations(context: Context): Boolean {
        val power = context.getSystemService(Context.POWER_SERVICE) as? PowerManager ?: return false
        return power.isIgnoringBatteryOptimizations(context.packageName)
    }

    fun describeBattery(ignoring: Boolean): String = if (ignoring) {
        "exempt (the system will not freeze Dunlin in the background)"
    } else {
        "optimised (normal; the media service and wake lock are what keep playback alive)"
    }

    /**
     * Opens the system's battery-optimisation **list**. Falls back to this app's own
     * settings page, then to the top-level settings, rather than throwing: a phone with an
     * unusual settings app must not crash Dunlin over a link.
     */
    fun openBatterySettings(context: Context) {
        open(
            context,
            Intent(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS),
            appSettings(context),
            Intent(Settings.ACTION_SETTINGS),
        )
    }

    /** Opens this app's notification settings, where a refused permission can be undone. */
    fun openNotificationSettings(context: Context) {
        // `minSdk` is 26, so ACTION_APP_NOTIFICATION_SETTINGS always exists; no version check.
        val channels = Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS)
            .putExtra(Settings.EXTRA_APP_PACKAGE, context.packageName)
        open(context, channels, appSettings(context), Intent(Settings.ACTION_SETTINGS))
    }

    private fun appSettings(context: Context): Intent =
        Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS)
            .setData(Uri.fromParts("package", context.packageName, null))

    private fun open(context: Context, vararg candidates: Intent) {
        for (intent in candidates) {
            val launched = runCatching {
                context.startActivity(intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
            }.isSuccess
            if (launched) return
            Log.w(ServiceLog.TAG, "settings link: ${intent.action} could not be opened")
        }
    }
}
