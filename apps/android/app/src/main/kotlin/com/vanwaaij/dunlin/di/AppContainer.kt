package com.vanwaaij.dunlin.di

import android.app.Application
import android.content.Context
import androidx.compose.runtime.Stable
import com.vanwaaij.dunlin.BuildConfig
import com.vanwaaij.dunlin.backend.Backend
import com.vanwaaij.dunlin.backend.fake.FakeBackend
import com.vanwaaij.dunlin.backend.rust.RustBackend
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
    private val scope: CoroutineScope,
) {

    init {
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
            return AppContainer(
                backend = backend,
                settings = settings,
                scope = CoroutineScope(SupervisorJob()),
            )
        }

        /** For tests and `@Preview`: a container over an explicit backend. */
        fun forTesting(backend: Backend, settings: SettingsStore, scope: CoroutineScope): AppContainer =
            AppContainer(backend, settings, scope)
    }
}
