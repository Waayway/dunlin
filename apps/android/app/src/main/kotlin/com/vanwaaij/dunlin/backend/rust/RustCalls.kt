package com.vanwaaij.dunlin.backend.rust

import com.vanwaaij.dunlin.backend.BackendResult
import uniffi.dunlin_ffi.DunlinException

/**
 * Where throwing stops.
 *
 * UniFFI turns the core's `DunlinError` into a [DunlinException] hierarchy, and every
 * `suspend` call on `DunlinCore` can throw one. [Backend][com.vanwaaij.dunlin.backend.Backend]
 * promises it never throws, so every call in [RustBackend] goes through here: a typed
 * error becomes [BackendResult.Failed] with the core's own message (each variant's
 * `Display` *is* the sentence the user should read, so nothing is reformatted).
 *
 * The second `catch` is the one that matters on a phone. A JNA failure — the library not
 * loading, an ABI mismatch, a cleaner running at the wrong moment — arrives as an
 * `Error`/`RuntimeException`, not as a `DunlinException`, and must not take the UI with
 * it. [lastFailure] keeps the newest one for Settings > Developer > Diagnostics, because
 * the user-facing message alone is not enough to debug a load failure.
 */
internal object RustCalls {

    @Volatile
    var lastFailure: String? = null
        private set

    /** Runs [body], converting any failure into [BackendResult.Failed]. */
    inline fun <T> result(body: () -> T): BackendResult<T> =
        try {
            BackendResult.Ok(body())
        } catch (error: DunlinException) {
            BackendResult.Failed(record(error.message ?: error::class.java.simpleName))
        } catch (error: Throwable) {
            if (error is kotlin.coroutines.cancellation.CancellationException) throw error
            BackendResult.Failed(record(unexpected(error)))
        }

    /**
     * A synchronous read (`loginStatus`, `playerState`, `allowAiTracks`) with a fallback.
     * Those three cannot fail in the core, but they still cross JNA, and a shell that
     * cannot render its first frame is worse than one that renders a default.
     */
    inline fun <T> readOr(fallback: T, body: () -> T): T =
        try {
            body()
        } catch (error: Throwable) {
            if (error is kotlin.coroutines.cancellation.CancellationException) throw error
            record(unexpected(error))
            fallback
        }

    fun unexpected(error: Throwable): String =
        "The Dunlin core failed: ${error::class.java.simpleName}: ${error.message ?: "no message"}"

    fun record(message: String): String {
        lastFailure = message
        CoreErrors.add(message)
        return message
    }
}
