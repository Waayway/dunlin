package com.vanwaaij.dunlin.car

import android.util.Log

/** The [CarLog] the app uses on a device: one tag, `adb logcat -s DunlinCar`. */
class LogcatCarLog : CarLog {
    override fun log(message: String) {
        Log.i(CarLog.TAG, message)
    }
}
