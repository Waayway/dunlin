package com.vanwaaij.dunlin

import android.app.Application
import android.os.StrictMode
import android.util.Log
import com.vanwaaij.dunlin.di.AppContainer
import com.vanwaaij.dunlin.perf.PerfTools

/**
 * The process's entry point, for two things that have to happen before any screen exists.
 *
 * 1. **StrictMode**, in debug and staging only. Network on the main thread is the classic
 *    way an app like this dies (`NetworkOnMainThreadException`), and a disk read on the
 *    main thread is how it stutters. Both are *logged* here and never fatal: a staging
 *    build is the one the owner is listening to music on, and killing it to prove a point
 *    about a 3 ms disk read would be the wrong trade. The violations go to logcat under the
 *    tag [STRICT_TAG], which is in the owner's `adb logcat` line.
 * 2. **Building the container**, which starts the real core on a background thread
 *    ([com.vanwaaij.dunlin.backend.rust.CoreFactory]). Doing it here rather than in
 *    `MainActivity.onCreate` buys the core the few hundred milliseconds the first frame
 *    takes, and it means the media session — which can be started by Android Auto with no
 *    Activity at all — finds the same container already on its way up.
 */
class DunlinApplication : Application() {

    override fun onCreate() {
        super.onCreate()
        if (PerfTools.available) installStrictMode()
        AppContainer.from(this)
    }

    /**
     * `penaltyLog` on everything, `penaltyDeath` on nothing.
     *
     * `detectAll()` rather than a list: a new kind of violation in a future Android version
     * is exactly the kind of thing worth seeing, and the cost of a logged violation is a
     * logcat line. The untagged-socket and non-SDK-interface checks are *not* excluded,
     * because JNA and the Rust core are both of those and the owner needs to be able to see
     * whether they are: the point of logging rather than crashing is that noise is
     * affordable.
     */
    private fun installStrictMode() {
        val thread = StrictMode.ThreadPolicy.Builder().detectAll()
        val vm = StrictMode.VmPolicy.Builder()
            .detectLeakedClosableObjects()
            .detectLeakedSqlLiteObjects()
            .detectActivityLeaks()
        // penaltyListener (API 28) is the only way to choose the tag; below it the
        // violations still appear, under StrictMode's own tag, which is why the README's
        // logcat line carries both.
        if (android.os.Build.VERSION.SDK_INT >= android.os.Build.VERSION_CODES.P) {
            val onViolation = StrictMode.OnThreadViolationListener { violation ->
                Log.w(STRICT_TAG, violation.message ?: violation::class.java.simpleName, violation)
            }
            thread.penaltyListener(SAME_THREAD, onViolation)
            vm.penaltyListener(SAME_THREAD) { violation ->
                Log.w(STRICT_TAG, violation.message ?: violation::class.java.simpleName, violation)
            }
        } else {
            thread.penaltyLog()
            vm.penaltyLog()
        }
        StrictMode.setThreadPolicy(thread.build())
        StrictMode.setVmPolicy(vm.build())
        Log.i(STRICT_TAG, "StrictMode is on (log only): thread and VM policies, nothing fatal")
    }

    private companion object {
        /** The tag the owner filters on; see `apps/android/README.md`, stage G. */
        const val STRICT_TAG = "DunlinStrict"

        /**
         * One log line does not need a thread of its own, and a violation reported on the
         * thread that caused it keeps the stack trace honest.
         */
        val SAME_THREAD = java.util.concurrent.Executor { it.run() }
    }
}
