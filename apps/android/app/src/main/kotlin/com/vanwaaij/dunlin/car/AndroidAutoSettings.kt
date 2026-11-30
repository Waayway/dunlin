package com.vanwaaij.dunlin.car

import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.provider.Settings
import androidx.core.net.toUri

/**
 * The deep link to Android Auto's own settings, where "Start music automatically" lives.
 * That toggle is Android Auto's, not the app's and not the car's: if it is off, nothing
 * this app does will make music start when the owner gets in the car.
 *
 * There is no documented public intent for that screen, so [candidates] is an ordered list
 * of attempts ending in the system's Connected devices page, and [open] takes the first
 * one that resolves. Nothing throws if none do.
 */
object AndroidAutoSettings {

    const val GEARHEAD = "com.google.android.projection.gearhead"

    /** Most specific first, each one a complete [Intent] to try. */
    fun candidates(): List<Intent> = listOf(
        // Android Auto's own settings activity, as launched from Connected devices.
        Intent(Intent.ACTION_MAIN).setComponent(
            ComponentName(GEARHEAD, "com.google.android.projection.gearhead.companion.SettingsActivity"),
        ),
        // The app's launcher entry (opens Android Auto, which shows its settings on phone).
        Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER).setPackage(GEARHEAD),
        // Android Auto's entry in the system app settings.
        Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS)
            .setData("package:$GEARHEAD".toUri()),
        // Last resort: Connected devices, where the Android Auto row lives.
        Intent(Settings.ACTION_SETTINGS),
    )

    /** True when something was opened. Never throws, whatever the phone has installed. */
    fun open(context: Context, log: CarLog = CarLog.None): Boolean {
        candidates().forEach { intent ->
            val resolved = context.packageManager.resolveActivity(intent, 0) != null
            if (!resolved) return@forEach
            return try {
                context.startActivity(intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
                log.log("opened Android Auto settings via ${intent.component ?: intent.action}")
                true
            } catch (e: android.content.ActivityNotFoundException) {
                log.log("Android Auto settings intent failed: ${e.message}")
                false
            }
        }
        log.log("no Android Auto settings intent resolved on this phone")
        return false
    }
}
