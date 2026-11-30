package com.vanwaaij.dunlin.di

import com.vanwaaij.dunlin.BuildConfig
import com.vanwaaij.dunlin.backend.BackendChoice
import com.vanwaaij.dunlin.backend.rust.RustDiagnostics

/**
 * What Settings > Developer > Diagnostics shows, and what the "Copy" button puts on the
 * clipboard. Plain strings and nothing else: it has to be readable in a chat message from
 * the owner when something on his phone does not work and this build is not in front of
 * anyone.
 *
 * Never a token, a URL with a code in it, or a secret value — only whether a secret could
 * be read (see [com.vanwaaij.dunlin.secrets] and the report).
 */
data class Diagnostics(
    val requested: BackendChoice,
    val active: BackendChoice,
    val buildType: String,
    val versionName: String,
    val libraryLoad: String,
    val coreVersion: String,
    val lastError: String?,
    val audioSink: String,
) {
    /** One line per fact, newest facts last: what gets copied to the clipboard. */
    fun asText(): String = buildString {
        appendLine("Dunlin Android diagnostics")
        appendLine("build:         $versionName ($buildType)")
        appendLine("backend asked: ${requested.id}")
        appendLine("backend live:  ${active.id}")
        appendLine("library load:  $libraryLoad")
        appendLine("core version:  $coreVersion")
        appendLine("audio sink:    $audioSink")
        appendLine("last error:    ${lastError ?: "none"}")
    }

    companion object {
        fun of(requested: BackendChoice, active: BackendChoice): Diagnostics = Diagnostics(
            requested = requested,
            active = active,
            buildType = BuildConfig.BUILD_TYPE,
            versionName = BuildConfig.VERSION_NAME,
            libraryLoad = RustDiagnostics.libraryLoad(),
            coreVersion = RustDiagnostics.coreVersion(),
            lastError = RustDiagnostics.lastError(),
            audioSink = RustDiagnostics.audioSink(),
        )
    }
}
