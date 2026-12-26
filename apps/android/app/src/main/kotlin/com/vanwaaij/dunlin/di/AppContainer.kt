package com.vanwaaij.dunlin.di

import android.app.Application
import android.content.Context
import android.util.Log
import androidx.compose.runtime.Stable
import androidx.media3.common.util.UnstableApi
import coil3.ImageLoader
import com.vanwaaij.dunlin.BuildConfig
import com.vanwaaij.dunlin.audio.ActiveOutputState
import com.vanwaaij.dunlin.audio.AndroidPcmOutput
import com.vanwaaij.dunlin.backend.Backend
import com.vanwaaij.dunlin.backend.BackendChoice
import com.vanwaaij.dunlin.backend.BackendResult
import com.vanwaaij.dunlin.backend.FakeOutput
import com.vanwaaij.dunlin.backend.LoginScenario
import com.vanwaaij.dunlin.backend.fake.FakeBackend
import com.vanwaaij.dunlin.backend.fake.FakeEqualizer
import com.vanwaaij.dunlin.backend.rust.CoreConfigs
import com.vanwaaij.dunlin.backend.rust.CoreFactory
import com.vanwaaij.dunlin.backend.rust.CoreStatus
import com.vanwaaij.dunlin.backend.rust.RustBackend
import com.vanwaaij.dunlin.backend.rust.RustCalls
import com.vanwaaij.dunlin.backend.rust.RustCore
import com.vanwaaij.dunlin.car.CarLog
import com.vanwaaij.dunlin.car.LogcatCarLog
import com.vanwaaij.dunlin.domain.OutputInfo
import com.vanwaaij.dunlin.domain.isSignedIn
import com.vanwaaij.dunlin.images.CoverLoaders
import com.vanwaaij.dunlin.notify.NotificationAccess
import com.vanwaaij.dunlin.notify.NotificationAccessReader
import com.vanwaaij.dunlin.notify.SystemSettingsLinks
import com.vanwaaij.dunlin.perf.showDeveloperTools
import com.vanwaaij.dunlin.playback.Media3SessionConnector
import com.vanwaaij.dunlin.playback.PlaybackLink
import com.vanwaaij.dunlin.secrets.EncryptedFileSecrets
import com.vanwaaij.dunlin.secrets.KeystoreCipher
import com.vanwaaij.dunlin.ui.favorites.FavoriteState
import com.vanwaaij.dunlin.ui.feedback.ActionFeedback
import com.vanwaaij.dunlin.ui.feedback.LogcatActionLog
import com.vanwaaij.dunlin.ui.feedback.UserAction
import com.vanwaaij.dunlin.ui.feedback.reportFailure
import java.io.File
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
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
    /**
     * Where a refused action becomes a sentence on screen and a line in logcat. One per
     * process, because the snackbar host is one per process (phase 9k).
     */
    val feedback: ActionFeedback = ActionFeedback(),
    /** Where the real core is: loading, ready or failed. [CoreStatus.NotStarted] on a fake. */
    val coreStatus: StateFlow<CoreStatus> = MutableStateFlow(CoreStatus.NotStarted),
    /**
     * The app's one cover `ImageLoader` (Coil), built by [CoverLoaders]. One per process,
     * because a second one would mean a second memory cache competing for the same heap and
     * a second LRU over the same directory.
     *
     * Null in `forTesting`: a JVM test and a `@Preview` have no `Context` to build a loader
     * from, and `LocalCoverLoader` treats null as "draw the placeholder", which is exactly
     * what those two want.
     */
    val covers: ImageLoader? = null,
    /**
     * Keeps `PlaybackService` running and a `MediaController` connected while playback is
     * active — the whole answer to "it stops a few seconds after I switch apps". Null in
     * `forTesting`, which has no `Context` to start a service with.
     */
    val playbackLink: PlaybackLink? = null,
    /**
     * The notification-permission state and the battery-optimisation state, read *fresh*
     * every time Diagnostics is drawn rather than cached: the user can grant, revoke or
     * exempt in the system settings while the app is running, and a line that remembers a
     * decision the user has since changed is worse than no line.
     *
     * Lambdas and not values for that reason, and lambdas rather than a `Context` field so
     * that `forTesting` needs neither.
     */
    private val notifications: () -> NotificationAccess = { NotificationAccess.NotAsked },
    private val batteryExempt: () -> Boolean = { false },
) {

    /**
     * Every heart in the app. App-scoped, so the same track's heart is the same heart in
     * Collection, in a search result, in the queue and on the album page, and so a write
     * the user started survives navigating away from the page that started it (phase 9k).
     *
     * Built here rather than passed in: it needs nothing the container has not already
     * got, and there must be exactly one.
     */
    val favorites: FavoriteState = FavoriteState(backend, feedback, scope)

    /**
     * Which output is playing, as this app told the core (phase 18). Written by
     * `playback.ActiveOutputs` from the media service and by the fake's developer switch
     * below; read by the equalizer screen. One per process, because there is one route.
     */
    val activeOutput: ActiveOutputState = ActiveOutputState()

    /**
     * The diagnostics block as it is *now*, rather than as it was when the container was
     * built: the core's state, the sign-in state, the audio counters and the error log all
     * change while the app runs, and the whole value of this screen is that the owner reads
     * it after something went wrong.
     */
    fun diagnosticsNow(): Diagnostics = Diagnostics.of(
        requested = diagnostics.requested,
        active = diagnostics.active,
        core = coreStatus.value,
        login = backend.loginStatus(),
        library = libraryLoad,
        notifications = notifications(),
        batteryExempt = batteryExempt(),
        network = backend.networkStats(),
        audioCache = backend.audioCache(),
        audioCacheUsage = backend.audioCacheUsage(),
    )

    /** What the last `library()` call answered; the one fact Diagnostics cannot read. */
    @Volatile
    var libraryLoad: String = "not loaded yet"
        private set

    /**
     * Asks the backend for the library once and writes down what happened, which is the
     * line owner stage A reads ("library loaded"). It is also the cheapest end-to-end test
     * of the whole stack — TLS, the TIDAL API, the session, the mapping — and it runs in
     * the background with nothing waiting on it.
     *
     * `restoreSession()` first: the probe can start before the sign-in gate has run, and
     * the call is local, idempotent and makes the answer honest rather than "signed out".
     */
    fun probeLibrary() {
        scope.launch { libraryLoad = describeLibrary() }
    }

    /** Settings > "Clear audio cache" (D17/phase 22b), behind the screen's own confirm. */
    fun clearAudioCache() {
        scope.launch {
            backend.clearAudioCache().reportFailure(feedback, UserAction.ClearAudioCache)
        }
    }

    /**
     * Settings > Playback speed (F-24). Live state, not persisted, so — unlike every
     * other Settings row above — there is nothing for [settings]/[SettingsStore] to hold
     * and nothing for the `init` block's collectors to watch: this calls the backend
     * directly, the same reasoning [clearAudioCache] uses for a one-shot write.
     */
    fun setSpeed(speed: Float) {
        scope.launch {
            backend.setSpeed(speed).reportFailure(feedback, UserAction.SetSpeed)
        }
    }

    private suspend fun describeLibrary(): String {
        backend.restoreSession()
        if (!backend.loginStatus().isSignedIn) return "not attempted: signed out"
        // Through the favourites holder, which is the other thing that needs this exact
        // call: one request at start answers both the diagnostics line and every heart,
        // and the holder's retries cover both.
        return when (val result = favorites.load()) {
            is BackendResult.Ok -> with(result.value) {
                "loaded: ${favoriteTracks.size} favourite tracks, " +
                    "${albums.size} albums, ${playlists.size} playlists"
            }

            is BackendResult.Failed -> "FAILED: ${result.message}"
            BackendResult.Loading -> "still loading"
        }
    }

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
        // Keep the backend's AI filter in step with the setting. A refused write is shown:
        // the setting would otherwise say one thing while the backend did another, which
        // for decision D4 means AI tracks playing after the owner switched them off.
        // `map { }.distinctUntilChanged()` on the one field each collector cares about —
        // the pattern `PlaybackLink` already uses — so a change to an unrelated setting
        // (a theme switch) does not re-push every backend setting and re-persist each one.
        scope.launch {
            settings.state.map { it.allowAiTracks }.distinctUntilChanged().collect { allowAiTracks ->
                backend.setAllowAiTracks(allowAiTracks)
                    .reportFailure(feedback, UserAction.SetAiFilter)
            }
        }
        // Settings > Read-ahead (D17/phase 22a), the same one-writer reasoning as the AI
        // filter above: the setting would otherwise say one thing while the backend did
        // another.
        scope.launch {
            settings.state.map { it.bufferAhead }.distinctUntilChanged().collect { bufferAhead ->
                backend.setBufferAhead(bufferAhead)
                    .reportFailure(feedback, UserAction.SetBufferAhead)
            }
        }
        // Settings > Autoplay (phase 25/D18), the same one-writer reasoning as read-ahead
        // above.
        scope.launch {
            settings.state.map { it.autoplay }.distinctUntilChanged().collect { autoplay ->
                backend.setAutoplay(autoplay)
                    .reportFailure(feedback, UserAction.SetAutoplay)
            }
        }
        // Settings > "Keep played tracks" (D17/phase 22b), the same one-writer reasoning.
        scope.launch {
            settings.state.map { it.audioCache }.distinctUntilChanged().collect { audioCache ->
                backend.setAudioCache(audioCache)
                    .reportFailure(feedback, UserAction.SetAudioCache)
            }
        }
        // Settings > Streaming quality (F-2), the same one-writer reasoning.
        scope.launch {
            settings.state.map { it.quality }.distinctUntilChanged().collect { quality ->
                backend.setQuality(quality)
                    .reportFailure(feedback, UserAction.SetQuality)
            }
        }
        // Settings > Crossfade (F-24), the same one-writer reasoning as read-ahead above.
        scope.launch {
            settings.state.map { it.crossfadeSecs }.distinctUntilChanged().collect { crossfadeSecs ->
                backend.setCrossfadeSecs(crossfadeSecs)
                    .reportFailure(feedback, UserAction.SetCrossfade)
            }
        }
        // Settings > Developer > Pretend output, the fake's stand-in for an AudioManager
        // route. Only the Kotlin fake has one to stand in for: on the Rust backends the
        // real route is pushed by `playback.ActiveOutputs` and must not be fought over.
        if (fake != null) {
            scope.launch {
                settings.state.map { it.fakeOutput }.distinctUntilChanged().collect { fakeOutput ->
                    val output = outputFor(fakeOutput)
                    fake.applyFakeOutput(output)
                    activeOutput.report(output)
                }
            }
        }
        // ...and start watching for the first play, which is what starts the media service.
        playbackLink?.start()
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

    /** Settings > Developer > Pretend output, as an [OutputInfo] the fake can report. */
    private fun outputFor(choice: FakeOutput): OutputInfo? = when (choice) {
        FakeOutput.None -> null
        FakeOutput.Car -> FakeEqualizer.CAR
        FakeOutput.Headphones -> FakeEqualizer.HEADPHONES
    }

    companion object {
        private const val TICK_MS = 500L

        /** The sink's own logcat tag; the owner greps it beside `DunlinCore`. */
        private const val AUDIO_TAG = "DunlinAudio"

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
        /**
         * The backend for a choice, and the choice that won.
         *
         * `rust` is now the real core and **does not fall back**: a core that will not
         * build answers every call with the message of the failure, which the login screen
         * shows beside a "Use demo data" button and Diagnostics shows in full. Silently
         * showing fixtures where the owner asked for his own library would be the one
         * failure mode he could not tell from "TIDAL is empty today".
         *
         * `rustfake` still builds its core inline. It is `Core::fake` — no disk, no
         * network, no session — so it costs a tokio runtime and nothing else, and when it
         * fails it falls back to the Kotlin fake so that a phone where the library will not
         * load still has a running app and a readable Diagnostics screen.
         */
        private fun backendFor(
            choice: BackendChoice,
            settings: SettingsStore,
            scope: CoroutineScope,
            application: Application,
            factory: CoreFactory,
        ): Pair<Backend, BackendChoice> = when (choice) {
            BackendChoice.Rust -> {
                factory.start(
                    config = CoreConfigs.of(application, settings.current),
                    secrets = secretsIn(application.filesDir),
                    sink = AndroidPcmOutput.sink { message -> Log.i(AUDIO_TAG, message) },
                )
                RustBackend(
                    provider = { factory.core() },
                    scope = scope,
                    unavailable = { factory.failure ?: "The Dunlin core is still starting." },
                ) to BackendChoice.Rust
            }

            BackendChoice.RustFake -> {
                val core = RustCore.fake(RUST_FAKE_SEED, secretsIn(application.filesDir))
                if (core == null) {
                    kotlinFake(settings) to BackendChoice.Fake
                } else {
                    RustBackend(core, scope) to BackendChoice.RustFake
                }
            }

            BackendChoice.Fake -> kotlinFake(settings) to BackendChoice.Fake
        }

        private fun kotlinFake(settings: SettingsStore) = FakeBackend(
            allowAiTracks = settings.current.allowAiTracks,
            loginScenario = settings.current.loginScenario,
        )

        /**
         * The backend a build opens with. A debug build may be left with a stored fake from
         * an earlier test; a staging or release build must ignore that and run what it was
         * assembled with, or the owner would be stuck in the fake with no switch to undo it.
         */
        internal fun requestedBackend(
            debug: Boolean,
            stored: BackendChoice,
            fallbackId: String,
        ): BackendChoice = if (debug) stored else BackendChoice.of(fallbackId)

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

        /**
         * `@OptIn(UnstableApi)`: the only Media3 surface the container touches is
         * [Media3SessionConnector], whose `@UnstableApi` comes from `MediaController` and
         * `SessionToken`. The alternative is marking the whole container unstable, which
         * would spread the marker across every screen that takes one.
         */
        @androidx.annotation.OptIn(markerClass = [UnstableApi::class])
        private fun build(application: Application): AppContainer {
            val settings = SettingsStore(
                application.getSharedPreferences("dunlin-settings", Context.MODE_PRIVATE),
            )
            val scope = CoroutineScope(SupervisorJob())
            // The developer switch only exists in a debug build; a staging or release
            // build always runs what it was assembled with.
            val requested = requestedBackend(showDeveloperTools, settings.current.backend, BuildConfig.BACKEND)
            val factory = CoreFactory(scope)
            val (backend, active) = backendFor(requested, settings, scope, application, factory)
            diagnostics = Diagnostics.of(requested = requested, active = active)
            return AppContainer(
                backend = backend,
                settings = settings,
                feedback = ActionFeedback(LogcatActionLog()),
                car = CarDeps.build(
                    backend = backend,
                    settings = settings,
                    filesDir = application.filesDir,
                    scope = scope,
                    log = LogcatCarLog(),
                ),
                scope = scope,
                coreStatus = factory.status,
                covers = CoverLoaders.build(application),
                playbackLink = PlaybackLink(
                    connector = Media3SessionConnector(application),
                    scope = scope,
                    playerState = backend.playerState,
                ),
                notifications = {
                    NotificationAccessReader.read(application, settings.current.notificationDenied)
                },
                batteryExempt = { SystemSettingsLinks.ignoringBatteryOptimisations(application) },
            ).also { if (active == BackendChoice.Rust) it.probeLibrary() }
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
