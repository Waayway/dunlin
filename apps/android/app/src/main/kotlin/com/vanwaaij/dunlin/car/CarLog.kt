package com.vanwaaij.dunlin.car

/**
 * Everything on the resume path logs through this, so one `adb logcat -s DunlinCar` shows
 * the whole story of a drive: who asked, what was stored, what was decided.
 *
 * It is an interface and not `android.util.Log` so the resume store, the recorder and the
 * policy stay plain Kotlin and run in JVM unit tests (`android.util.Log` is not mocked
 * there and throws). The Android implementation is `car.LogcatCarLog`.
 */
fun interface CarLog {
    fun log(message: String)

    companion object {
        /** For tests and for code paths that must not log. */
        val None: CarLog = CarLog { }

        /** The one tag this phase uses. */
        const val TAG = "DunlinCar"
    }
}
