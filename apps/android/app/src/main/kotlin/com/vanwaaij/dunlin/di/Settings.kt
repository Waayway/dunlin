package com.vanwaaij.dunlin.di

import com.vanwaaij.dunlin.BuildConfig
import com.vanwaaij.dunlin.backend.BackendChoice
import com.vanwaaij.dunlin.backend.FakeOutput
import com.vanwaaij.dunlin.backend.LoginScenario
import com.vanwaaij.dunlin.domain.AudioCacheSettings
import com.vanwaaij.dunlin.domain.BufferAhead
import com.vanwaaij.dunlin.domain.Quality
import com.vanwaaij.dunlin.resume.ResumeSettings
import com.vanwaaij.dunlin.ui.theme.ThemeChoice

/**
 * The few settings the phase 9a app has. Short on purpose: the real settings live in the
 * shared Rust store and arrive in phase 8.
 */
data class Settings(
    /**
     * Decision D4. Default OFF: the owner wants AI-tagged tracks filtered unless he opts
     * in. (The desktop decisions log writes the default as ON; this brief overrides it for
     * the phone, and the switch flips either way in one tap.)
     */
    val allowAiTracks: Boolean = false,
    val quality: Quality = Quality.Lossless,
    /**
     * D17/phase 22a. `Long` out of the box, same as the shared core's own default: fetches
     * the current and next track ahead of time so a weak connection does not interrupt
     * playback, at the cost of mobile data for a next track that may be skipped.
     */
    val bufferAhead: BufferAhead = BufferAhead.Long,
    /**
     * Phase 25/D18. On out of the box, same as the shared core's own default: when the
     * queue runs out (repeat off, nothing queued after the current track), keep
     * playing recommendations seeded from it instead of stopping.
     */
    val autoplay: Boolean = true,
    /**
     * D17/phase 22b. Off out of the box: keeps a complete copy of a played track in
     * this device's private storage, up to the chosen size, so it plays again with no
     * network at all.
     */
    val audioCache: AudioCacheSettings = AudioCacheSettings(),
    /**
     * F-24. How long the next track overlaps the one playing, in seconds; `0` is
     * gapless, same as the shared core's own default.
     */
    val crossfadeSecs: Int = 0,
    val theme: ThemeChoice = ThemeChoice.System,
    /**
     * Frame-stats measuring and its small overlay. Default OFF, and the switch only
     * appears in a debug build (`com.vanwaaij.dunlin.perf.showDeveloperTools`): measuring
     * costs a per-frame listener.
     */
    val showFrameStats: Boolean = false,
    /**
     * Which backend the next app start builds. Defaults to `BuildConfig.BACKEND`; only a
     * debug build offers the switch (Settings > Developer).
     */
    val backend: BackendChoice = BackendChoice.of(BuildConfig.BACKEND),
    /**
     * Which scripted sign-in the Kotlin fake plays — Settings > Developer, debug builds
     * only, and the only way to reach the login screen's states without a TIDAL account.
     * Unlike [backend] it applies immediately: the fake's session resets.
     */
    val loginScenario: LoginScenario = LoginScenario.DEFAULT,
    /**
     * Which output the Kotlin fake pretends is playing — Settings > Developer, debug
     * builds only, and the only way to exercise the per-output equalizer on this host.
     * See [com.vanwaaij.dunlin.backend.FakeOutput]; ignored by the Rust backends.
     */
    val fakeOutput: FakeOutput = FakeOutput.DEFAULT,
    /**
     * "What to resume" — Settings > Android Auto and car. Applies when Android Auto, a
     * Bluetooth button or the system asks this app to resume; see
     * [com.vanwaaij.dunlin.resume.ResumePolicy].
     */
    val resume: ResumeSettings = ResumeSettings(),
    /**
     * Whether the POST_NOTIFICATIONS dialog was shown and refused. Remembered so the app
     * never asks twice: see `notify/NotificationPermission`.
     */
    val notificationDenied: Boolean = false,
    /**
     * "Reduce motion" (Settings, default OFF). Springs and cross-fades become one frame and
     * every ambient loop — the equalizer bars, the shimmer, the breathing empty states —
     * stops. It is the app's own switch and sits *on top of* the system animator duration
     * scale, which Compose already applies to every spec in
     * [com.vanwaaij.dunlin.ui.motion.Motion]: a phone with "remove animations" on needs
     * none of this, and this is for the phone that does not.
     */
    val reduceMotion: Boolean = false,
)
