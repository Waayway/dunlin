package com.vanwaaij.dunlin.backend.rust

import uniffi.dunlin_ffi.DunlinCore
import uniffi.dunlin_ffi.DunlinCoreInterface
import uniffi.dunlin_ffi.SecretStoreCallback

/**
 * Builds a [DunlinCoreInterface], and remembers how it went.
 *
 * Loading a native library is the one step in this app that can fail for reasons no unit
 * test on a build host can reach: a missing ABI, a stripped symbol, a JNA that cannot find
 * `libjnidispatch.so`. When it fails the app must still start and must say *why*, which is
 * what [LoadOutcome] and Settings > Developer > Diagnostics are for — a blank screen with
 * nothing in logcat is the worst possible outcome on someone else's phone.
 */
internal object RustCore {

    /** What happened the last time a core was built. Read by the Diagnostics card. */
    sealed interface LoadOutcome {
        data object NotAttempted : LoadOutcome

        data class Loaded(val kind: String) : LoadOutcome

        data class Failed(val message: String) : LoadOutcome
    }

    @Volatile
    var outcome: LoadOutcome = LoadOutcome.NotAttempted
        private set

    /**
     * The Rust core wired from fakes: no network, no account, no audio device. Everything
     * between Kotlin and Rust is real — the library, JNA, the records, the error enum, the
     * player subscription — which is exactly what makes it the first thing to try on a
     * phone.
     */
    fun fake(seed: ULong, secrets: SecretStoreCallback?): DunlinCoreInterface? =
        if (secrets == null) {
            attempt("fake(seed=$seed)") { DunlinCore.fake(seed) }
        } else {
            // The same fake world, but reading and writing its secrets through the
            // Keystore-backed store. It is what makes stage A exercise the Kotlin→Rust
            // callback direction as well as Rust→Kotlin, on a real phone.
            attempt("fake(seed=$seed) + Keystore secrets") {
                DunlinCore.fakeWithSecretStore(seed, secrets)
            }
        }

    private inline fun attempt(kind: String, build: () -> DunlinCoreInterface): DunlinCoreInterface? =
        try {
            build().also { outcome = LoadOutcome.Loaded(kind) }
        } catch (error: Throwable) {
            outcome = LoadOutcome.Failed(RustCalls.record(RustCalls.unexpected(error)))
            null
        }
}
