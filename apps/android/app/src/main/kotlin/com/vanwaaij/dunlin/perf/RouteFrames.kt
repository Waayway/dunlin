package com.vanwaaij.dunlin.perf

/**
 * One route's frame tally: how many frames were drawn while that screen was on top, how
 * many of them JankStats called janky, and the worst single frame.
 *
 * Plain Kotlin and immutable, so the aggregation is unit-tested on the JVM without a device.
 */
data class RouteFrames(
    val route: String,
    val frames: Long = 0,
    val jankyFrames: Long = 0,
    val worstFrameNanos: Long = 0,
) {

    /** This tally plus one more frame. */
    fun record(durationNanos: Long, isJank: Boolean): RouteFrames = copy(
        frames = frames + 1,
        jankyFrames = jankyFrames + if (isJank) 1 else 0,
        worstFrameNanos = if (durationNanos > worstFrameNanos) durationNanos else worstFrameNanos,
    )

    val jankyPercent: Int get() = if (frames == 0L) 0 else ((jankyFrames * 100) / frames).toInt()

    /** The line that goes to logcat under the `DunlinJank` tag. */
    val summary: String
        get() = "$route: $frames frames, $jankyFrames janky ($jankyPercent%), " +
            "worst ${millis(worstFrameNanos)} ms"

    companion object {
        /**
         * Nanoseconds as milliseconds with one decimal, without `String.format`: the
         * listener runs on every frame, and this must not allocate a formatter or depend
         * on the device locale's decimal separator.
         */
        fun millis(nanos: Long): String {
            val tenths = nanos / 100_000
            return "${tenths / 10}.${tenths % 10}"
        }
    }
}
