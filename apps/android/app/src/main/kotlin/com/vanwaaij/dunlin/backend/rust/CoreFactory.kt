package com.vanwaaij.dunlin.backend.rust

import com.vanwaaij.dunlin.secrets.MemorySecrets
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import uniffi.dunlin_ffi.CoreConfig
import uniffi.dunlin_ffi.DunlinCore
import uniffi.dunlin_ffi.DunlinCoreInterface
import uniffi.dunlin_ffi.PcmSinkCallback
import uniffi.dunlin_ffi.SecretStoreCallback

/** Where the one real core is, from the shell's point of view. */
sealed interface CoreStatus {

    data object NotStarted : CoreStatus

    /** Being built, on a background thread. The shell shows its "checking" splash. */
    data object Loading : CoreStatus

    data class Ready(val kind: String) : CoreStatus

    /** The message is the whole diagnostic channel from a phone nobody here can reach. */
    data class Failed(val message: String) : CoreStatus
}

/**
 * Builds the one real [DunlinCore] per process, **off the main thread**, and remembers how
 * it went.
 *
 * Why not simply in `AppContainer`: `DunlinCore.real` opens a settings file, a SQLite
 * database and a cover cache, starts a tokio runtime and restores a session from the
 * Keystore. That is tens of milliseconds at best and a disk stall at worst, and
 * `AppContainer.from(...)` is called from `Activity.onCreate` and `Service.onCreate` —
 * both on the main thread. So construction is an `async` on [Dispatchers.IO] started as
 * the process comes up (see `DunlinApplication`), and everything that needs the core
 * `await`s it. The shell's sign-in gate already starts in its "checking" state and its
 * first call is `restoreSession()`, so the splash stays up until the core is there without
 * a second loading screen being invented for it.
 *
 * One per process, and only one: a second `DunlinCore.real` over the same directories would
 * be a second SQLite handle, a second tokio runtime and a second `AudioTrack`.
 */
class CoreFactory(
    private val scope: CoroutineScope,
    private val build: (CoreConfig, SecretStoreCallback?, PcmSinkCallback) -> DunlinCoreInterface =
        ::buildReal,
) {

    private val _status = MutableStateFlow<CoreStatus>(CoreStatus.NotStarted)
    val status: StateFlow<CoreStatus> = _status.asStateFlow()

    @Volatile
    private var started: Deferred<DunlinCoreInterface?>? = null

    /**
     * Starts the build if it has not started. Returns immediately; call [core] to wait.
     * Idempotent by the `started` field, which is the "once per process" guarantee.
     */
    @Synchronized
    fun start(
        config: CoreConfig,
        secrets: SecretStoreCallback?,
        sink: PcmSinkCallback,
    ) {
        if (started != null) return
        _status.value = CoreStatus.Loading
        started = scope.async(Dispatchers.IO) {
            try {
                val core = build(config, secrets, sink)
                _status.value = CoreStatus.Ready(describe(core, secrets))
                core
            } catch (error: Throwable) {
                if (error is kotlin.coroutines.cancellation.CancellationException) throw error
                val message = RustCalls.record(RustCalls.unexpected(error))
                _status.value = CoreStatus.Failed(message)
                null
            }
        }
    }

    /**
     * The core, or `null` when it could not be built. Suspends until the build finishes;
     * every caller is already inside a coroutine, because every member of `Backend` that
     * needs the core is a `suspend` function.
     */
    suspend fun core(): DunlinCoreInterface? = started?.await()

    /** What is known without waiting: for Diagnostics and for the login screen's card. */
    val failure: String? get() = (status.value as? CoreStatus.Failed)?.message

    private fun describe(core: DunlinCoreInterface, secrets: SecretStoreCallback?): String {
        val info = core.info()
        val secretStore = if (secrets == null) "no secret store" else "Keystore secrets"
        return if (info == null) {
            "real core, $secretStore"
        } else {
            buildString {
                append("real core, ").append(secretStore)
                append(", settings ").append(if (info.settingsPersisted) "persisted" else "NOT persisted")
                append(", history ").append(if (info.historyPersisted) "open" else "NOT open")
                append(", covers ").append(if (info.imagesCached) "cached" else "NOT cached")
                append(", TLS roots ").append(info.tlsRootStore).append(" (").append(info.tlsRootCount).append(")")
            }
        }
    }

    companion object {

        /**
         * The real constructor, and the only call to it in the app. A `null` secret store
         * is not allowed here: `DunlinCore.real` takes one, and without it there is nothing
         * to keep a session in — the Keystore being unavailable is reported by
         * [com.vanwaaij.dunlin.di.AppContainer] and answered with an in-memory store so the
         * app still runs for one session.
         */
        private fun buildReal(
            config: CoreConfig,
            secrets: SecretStoreCallback?,
            sink: PcmSinkCallback,
        ): DunlinCoreInterface = DunlinCore.real(config, secrets ?: MemorySecrets(), sink)
    }
}
