package com.vanwaaij.dunlin.resume

/**
 * One line of "Why did/didn't it start?". [requestedBy] is the controller's package name
 * as Media3 reports it — `com.google.android.projection.gearhead` for Android Auto,
 * `com.android.systemui` for the system's resumption notification,
 * `com.android.bluetooth` for a Bluetooth media button — or `dunlin` for the app's own
 * "Test resume now" button.
 */
data class ResumeLogEntry(
    val atEpochMs: Long,
    val requestedBy: String,
    val verdict: String,
    val reason: String,
) {
    companion object {
        /** The app itself, from the "Test resume now" button. */
        const val SELF = "dunlin"
    }
}
