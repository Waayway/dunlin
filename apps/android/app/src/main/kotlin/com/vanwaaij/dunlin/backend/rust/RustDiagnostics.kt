package com.vanwaaij.dunlin.backend.rust

/**
 * The FFI's side of [com.vanwaaij.dunlin.di.Diagnostics]. Public so the Settings screen can
 * read it without importing anything else from this package — the UI must not see
 * `DunlinCore`, and this is the one seam where it needs a fact about it.
 */
object RustDiagnostics {

    fun libraryLoad(): String = when (val outcome = RustCore.outcome) {
        RustCore.LoadOutcome.NotAttempted -> "not attempted (the Kotlin fake is running)"
        is RustCore.LoadOutcome.Loaded -> "libdunlin_ffi.so loaded, ${outcome.kind}"
        is RustCore.LoadOutcome.Failed -> "FAILED: ${outcome.message}"
    }

    /**
     * The core does not export a version string, so this is the next best honest answer:
     * the UniFFI contract this Kotlin was generated against. A mismatch between the
     * bindings and the library is the classic FFI failure, and `gen-bindings.sh` reads the
     * metadata out of the library it is about to be used with, so a build can only be
     * consistent — this line says *which* build.
     */
    fun coreVersion(): String = "uniffi 0.33, bindings generated from the packaged library"

    fun lastError(): String? = RustCalls.lastFailure

    /** Filled in when the Kotlin `AudioTrack` sink exists; see the report's step 7. */
    fun audioSink(): String = AudioSinkStats.describe()
}
