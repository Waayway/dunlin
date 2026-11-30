package com.vanwaaij.dunlin.perf

import com.vanwaaij.dunlin.BuildConfig

/**
 * Whether the measuring tools may be offered at all. They exist in the debug and staging
 * builds only: a release build must not carry a frame-stats overlay or a logcat firehose.
 *
 * The switch itself still defaults to off, so even a debug build measures nothing until the
 * owner asks for it — JankStats adds a per-frame listener, and that is not free.
 */
object PerfTools {

    const val STAGING_BUILD_TYPE = "staging"

    val available: Boolean = BuildConfig.DEBUG || BuildConfig.BUILD_TYPE == STAGING_BUILD_TYPE
}
