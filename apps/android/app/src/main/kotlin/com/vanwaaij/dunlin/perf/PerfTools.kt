package com.vanwaaij.dunlin.perf

import com.vanwaaij.dunlin.BuildConfig

/**
 * Whether StrictMode's logging may run at all ([com.vanwaaij.dunlin.DunlinApplication]).
 * Debug and staging only: a release build must not carry a logcat firehose. For the
 * backend switch, fake sign-in, pretend output and frame-stats switch, which are debug
 * only, see [com.vanwaaij.dunlin.perf.showDeveloperTools] instead.
 */
object PerfTools {

    const val STAGING_BUILD_TYPE = "staging"

    val available: Boolean = BuildConfig.DEBUG || BuildConfig.BUILD_TYPE == STAGING_BUILD_TYPE
}
