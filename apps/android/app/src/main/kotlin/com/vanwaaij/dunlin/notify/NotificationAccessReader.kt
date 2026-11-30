package com.vanwaaij.dunlin.notify

import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import androidx.core.content.ContextCompat

/**
 * The platform half of [NotificationPermission]: the three facts it needs, read from the
 * system. Every decision is in [NotificationPermission], which is where the tests are.
 */
object NotificationAccessReader {

    /** Whether this Android version has a runtime permission for notifications at all. */
    val isRuntimePermission: Boolean
        get() = Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU

    fun read(context: Context, wasDenied: Boolean): NotificationAccess {
        val needsPermission = isRuntimePermission
        val granted = !needsPermission || ContextCompat.checkSelfPermission(
            context,
            Manifest.permission.POST_NOTIFICATIONS,
        ) == PackageManager.PERMISSION_GRANTED
        return NotificationPermission.stateOf(
            needsPermission = needsPermission,
            granted = granted,
            wasDenied = wasDenied,
        )
    }
}
