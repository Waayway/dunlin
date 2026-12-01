package com.vanwaaij.dunlin.ui.feedback

/**
 * Where a refused action is written down, so `adb logcat -s DunlinAction` is the whole
 * story of what the phone asked for and what TIDAL answered.
 *
 * An interface and not `android.util.Log` for the same reason as
 * [com.vanwaaij.dunlin.car.CarLog]: the mapping and the queue stay plain Kotlin and run in
 * JVM unit tests, where `android.util.Log` is not mocked and throws. The device
 * implementation is [LogcatActionLog].
 */
fun interface ActionLog {
    fun log(line: String)

    companion object {
        /** `adb logcat -s DunlinAction`, beside `DunlinCore`. */
        const val TAG: String = "DunlinAction"

        /** For tests, previews and the code paths that must not log. */
        val None: ActionLog = ActionLog { }
    }
}
