package com.vanwaaij.dunlin.di

import android.app.Application
import android.content.Context
import androidx.compose.runtime.Stable
import com.vanwaaij.dunlin.BuildConfig
import com.vanwaaij.dunlin.backend.Backend
import com.vanwaaij.dunlin.backend.fake.FakeBackend
import com.vanwaaij.dunlin.backend.rust.RustBackend
import com.vanwaaij.dunlin.car.CarLog
import com.vanwaaij.dunlin.car.LogcatCarLog
import java.io.File
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch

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

    companion object {
        private const val TICK_MS = 500L

        @Volatile
        private var instance: AppContainer? = null

        fun from(application: Application): AppContainer =
            instance ?: synchronized(this) {
                instance ?: build(application).also { instance = it }
            }

        private fun build(application: Application): AppContainer {
            val settings = SettingsStore(
                application.getSharedPreferences("dunlin-settings", Context.MODE_PRIVATE),
            )
            val backend: Backend = when (BuildConfig.BACKEND) {
                "rust" -> RustBackend()
                else -> FakeBackend(allowAiTracks = settings.current.allowAiTracks)
            }
            val scope = CoroutineScope(SupervisorJob())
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
