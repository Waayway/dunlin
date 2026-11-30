package com.vanwaaij.dunlin.di

import android.app.Application
import android.content.Context
import androidx.compose.runtime.Stable
import com.vanwaaij.dunlin.BuildConfig
import com.vanwaaij.dunlin.backend.Backend
import com.vanwaaij.dunlin.backend.BackendChoice
import com.vanwaaij.dunlin.backend.LoginScenario
import com.vanwaaij.dunlin.backend.fake.FakeBackend
import com.vanwaaij.dunlin.backend.rust.RustBackend
import com.vanwaaij.dunlin.backend.rust.RustCalls
import com.vanwaaij.dunlin.backend.rust.RustCore
import com.vanwaaij.dunlin.car.CarLog
import com.vanwaaij.dunlin.car.LogcatCarLog
import com.vanwaaij.dunlin.perf.PerfTools
import com.vanwaaij.dunlin.secrets.EncryptedFileSecrets
import com.vanwaaij.dunlin.secrets.KeystoreCipher
import java.io.File
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import uniffi.dunlin_ffi.SecretStoreCallback

/**
 * Manual DI: one container, created once, handed down the composition. No Hilt — the graph
 * is three objects deep and a framework would only hide which backend is live.
 *
 * The backend is chosen by `BuildConfig.BACKEND`, which comes from the Gradle property
 * `dunlin.backend` and defaults to `fake`. Phase 8 builds with `-Pdunlin.backend=rust`;
 * no screen changes.
 *
 * `@Stable` because it is built once per process and its properties never change identity.
 * Without it the Compose compiler treats every `*Route` that takes a container as having an
 * unstable parameter, which the stability report showed eleven times.
 */
@Stable
class AppContainer private constructor(
    val backend: Backend,
    val settings: SettingsStore,
    /** The resume store, recorder, policy and browse tree; see [CarDeps]. */
    val car: CarDeps,
    private val scope: CoroutineScope,
) {

    init {
        // Start writing the resume state down immediately: the owner's complaint is that
        // his player forgets what was playing, and the fix is only as good as the moment
        // recording starts.
        car.recorder.start()
        // The fake player needs something to drive its position. A real backend ticks
        // itself, so this is the one place that knows the backend is simulated.
        val fake = backend as? FakeBackend
        if (fake != null) {
            scope.launch {
                while (isActive) {
                    delay(TICK_MS)
                    fake.tick(TICK_MS)
                }
            }
        }
        // Keep the backend's AI filter in step with the setting.
        scope.launch {
            settings.state.collect { backend.setAllowAiTracks(it.allowAiTracks) }
        }
    }

    /**
     * Settings > Developer > Fake sign-in. Applied here and not by a collector over the
     * settings flow, because the caller has to know *when* the session has been reset
     * before it asks the login gate to re-read it — two writers racing over one session is
     * exactly the bug this phase is meant to remove.
     *
     * A no-op on the Rust backends: they have a real session, which this must not touch.
     */
    suspend fun applyLoginScenario(scenario: LoginScenario) {
        (backend as? FakeBackend)?.applyLoginScenario(scenario)
    }

    companion object {
        private const val TICK_MS = 500L

        /** The seed `rustfake` builds `Core::fake` with; the same world every run. */
        private const val RUST_FAKE_SEED: ULong = 20_261_130uL

        @Volatile
        private var instance: AppContainer? = null

        /**
         * How the live backend was chosen and how the native library loaded. Set when the
         * container is built, read by Settings > Developer. A property of the companion and
         * not of the container, because the Diagnostics card has to be able to say "the
         * Rust core was asked for and the library did not load, so the fake is running" —
         * which is a fact about the choosing, not about the backend that won.
         */
        @Volatile
        var diagnostics: Diagnostics = Diagnostics.of(BackendChoice.DEFAULT, BackendChoice.DEFAULT)
            private set

        /**
         * The requested backend, or the Kotlin fake when the Rust one cannot be built.
         *
         * Falling back rather than crashing is deliberate: a phone where the library does
         * not load must still show a working app with a Diagnostics card that says why,
         * because that message is the whole of what can be sent back from a phone this
         * host cannot reach.
         */
        private fun backendFor(
            choice: BackendChoice,
            settings: SettingsStore,
            scope: CoroutineScope,
            filesDir: File,
        ): Pair<Backend, BackendChoice> {
            val core = when (choice) {
                BackendChoice.Fake -> null
                BackendChoice.RustFake -> RustCore.fake(RUST_FAKE_SEED, secretsIn(filesDir))
                // The real wiring constructor is not exported yet (see the phase 9e
                // report, step 6). `rustfake` is the one that proves the FFI today.
                BackendChoice.Rust -> null
            }
            return if (core == null) {
                FakeBackend(
                    allowAiTracks = settings.current.allowAiTracks,
                    loginScenario = settings.current.loginScenario,
                ) to BackendChoice.Fake
            } else {
                RustBackend(core, scope) to choice
            }
        }

        /**
         * The Keystore-backed secret store, in its own subdirectory of the app's private
         * files. Null when the AndroidKeyStore is unavailable (it is a device provider, so
         * it is absent in a JVM test), in which case the core gets no store and the app
         * still runs - it simply cannot remember a sign-in.
         */
        private fun secretsIn(filesDir: File): SecretStoreCallback? =
            try {
                EncryptedFileSecrets(File(filesDir, "secrets"), KeystoreCipher())
            } catch (error: Throwable) {
                RustCalls.record("the Keystore is unavailable: ${error::class.java.simpleName}")
                null
            }

        fun from(application: Application): AppContainer =
            instance ?: synchronized(this) {
                instance ?: build(application).also { instance = it }
            }

        private fun build(application: Application): AppContainer {
            val settings = SettingsStore(
                application.getSharedPreferences("dunlin-settings", Context.MODE_PRIVATE),
            )
            val scope = CoroutineScope(SupervisorJob())
            // The developer switch only exists in a debug or staging build; a release
            // build always runs what it was assembled with.
            val requested =
                if (PerfTools.available) settings.current.backend else BackendChoice.of(BuildConfig.BACKEND)
            val (backend, active) = backendFor(requested, settings, scope, application.filesDir)
            diagnostics = Diagnostics.of(requested = requested, active = active)
            return AppContainer(
                backend = backend,
                settings = settings,
                car = CarDeps.build(
                    backend = backend,
                    settings = settings,
                    filesDir = application.filesDir,
                    scope = scope,
                    log = LogcatCarLog(),
                ),
                scope = scope,
            )
        }

        /** For tests and `@Preview`: a container over an explicit backend. */
        fun forTesting(
            backend: Backend,
            settings: SettingsStore,
            scope: CoroutineScope,
            filesDir: File,
        ): AppContainer = AppContainer(
            backend = backend,
            settings = settings,
            car = CarDeps.build(backend, settings, filesDir, scope, CarLog.None),
            scope = scope,
        )
    }
}
