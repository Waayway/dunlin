package com.vanwaaij.dunlin.ui.feedback

import android.util.Log

/** The [ActionLog] the app uses on a device: one tag, `adb logcat -s DunlinAction`. */
class LogcatActionLog : ActionLog {
    override fun log(line: String) {
        // Warn, not info: these are the lines the owner is asked to send back, and a
        // `logcat *:W` already shows them.
        Log.w(ActionLog.TAG, line)
    }
}
