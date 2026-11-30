package com.vanwaaij.dunlin.perf

import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import android.util.Log
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.platform.LocalView
import androidx.metrics.performance.JankStats

/**
 * Wires JankStats to [FrameStats] while [enabled] is true, and nothing at all when it is
 * false: no listener is registered, so an unmeasured build pays nothing per frame.
 *
 * Frames are attributed to [route] (the current navigation destination) rather than through
 * `PerformanceMetricsState`, because the route is already a plain string here and the
 * attribution then lives in one testable place.
 *
 * [overlayLine] receives the same line that goes to logcat, as state the small on-screen
 * overlay reads. It is written, never read, here — so turning the stats on does not make
 * this composable's caller recompose twice a second.
 */
@Composable
fun JankMonitor(
    route: String?,
    enabled: Boolean,
    stats: FrameStats,
    overlayLine: MutableState<String>,
) {
    val view = LocalView.current
    val currentRoute = rememberUpdatedState(route)

    DisposableEffect(view, enabled, stats) {
        val window = view.context.findActivity()?.window
        if (!enabled || window == null) {
            overlayLine.value = ""
            return@DisposableEffect onDispose { }
        }
        stats.reset()
        val jankStats = JankStats.createAndTrack(window) { frame ->
            val line = stats.record(
                route = currentRoute.value ?: FrameStats.UNKNOWN_ROUTE,
                frameStartNanos = frame.frameStartNanos,
                durationNanos = frame.frameDurationUiNanos,
                isJank = frame.isJank,
            )
            if (line != null) {
                Log.d(FrameStats.LOG_TAG, line)
                overlayLine.value = line
            }
        }
        onDispose {
            jankStats.isTrackingEnabled = false
            stats.all().forEach { Log.d(FrameStats.LOG_TAG, "final ${it.summary}") }
            overlayLine.value = ""
        }
    }
}

/** The [FrameStats] for this composition. One per app, so the tallies survive navigation. */
@Composable
fun rememberFrameStats(): FrameStats = remember { FrameStats() }

private tailrec fun Context.findActivity(): Activity? = when (this) {
    is Activity -> this
    is ContextWrapper -> baseContext.findActivity()
    else -> null
}
