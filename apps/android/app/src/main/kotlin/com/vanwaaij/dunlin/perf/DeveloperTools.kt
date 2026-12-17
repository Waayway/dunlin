package com.vanwaaij.dunlin.perf

import com.vanwaaij.dunlin.BuildConfig

/**
 * Whether the backend switch, fake sign-in, pretend output and frame-stats switch may be
 * offered at all: the debug build only. A staging or release build must run what it was
 * assembled with, with no UI path back into a fake.
 */
val showDeveloperTools: Boolean = developerToolsVisible(BuildConfig.BUILD_TYPE)

/** [showDeveloperTools] as a pure function of the build type, so it can be tested directly. */
internal fun developerToolsVisible(buildType: String): Boolean = buildType == "debug"
