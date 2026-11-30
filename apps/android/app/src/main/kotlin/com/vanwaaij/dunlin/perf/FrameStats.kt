package com.vanwaaij.dunlin.perf

/**
 * Accumulates [RouteFrames] per route and decides when a line is worth logging.
 *
 * Deliberately pure: no Android, no Compose, no clock of its own — the frame timestamp
 * comes from JankStats. That is what makes the aggregation testable on the JVM, and it
 * keeps the per-frame work down to one map lookup plus a copy.
 *
 * The caller (see `JankMonitor`) does the logging; this class only says what to log.
 */
class FrameStats(private val reportEveryNanos: Long = DEFAULT_REPORT_EVERY_NANOS) {

    private val routes = LinkedHashMap<String, RouteFrames>()
    private var lastRoute: String? = null
    private var reportClockNanos = 0L
    private var started = false

    /**
     * Records one frame and returns the line to log, or null when nothing is due.
     *
     * A line comes out when the route changed (the screen that was just left gets its
     * summary immediately) or when [reportEveryNanos] has passed since the last line.
     */
    fun record(route: String, frameStartNanos: Long, durationNanos: Long, isJank: Boolean): String? {
        val previous = lastRoute
        val left = if (previous != null && previous != route) routes[previous] else null
        lastRoute = route

        val tally = (routes[route] ?: RouteFrames(route)).record(durationNanos, isJank)
        routes[route] = tally

        if (left != null) {
            started = true
            reportClockNanos = frameStartNanos
            return left.summary
        }
        if (!started) {
            started = true
            reportClockNanos = frameStartNanos
            return null
        }
        if (frameStartNanos - reportClockNanos < reportEveryNanos) return null
        reportClockNanos = frameStartNanos
        return tally.summary
    }

    /** Every route seen so far, in the order it was first seen. */
    fun all(): List<RouteFrames> = routes.values.toList()

    fun forRoute(route: String): RouteFrames? = routes[route]

    /** The route with the worst single frame, which is the one worth looking at first. */
    fun worst(): RouteFrames? = routes.values.maxByOrNull { it.worstFrameNanos }

    fun reset() {
        routes.clear()
        lastRoute = null
        reportClockNanos = 0
        started = false
    }

    companion object {
        /** One line every two seconds is enough to read while using the app. */
        const val DEFAULT_REPORT_EVERY_NANOS = 2_000_000_000L

        /** The logcat tag: `adb logcat -s DunlinJank`. */
        const val LOG_TAG = "DunlinJank"

        /** What a frame is attributed to before the first destination is known. */
        const val UNKNOWN_ROUTE = "(starting)"
    }
}
