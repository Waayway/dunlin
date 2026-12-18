package com.vanwaaij.dunlin.di

import com.vanwaaij.dunlin.BuildConfig
import com.vanwaaij.dunlin.audio.AudioSinkReport
import com.vanwaaij.dunlin.backend.BackendChoice
import com.vanwaaij.dunlin.backend.rust.CoreErrors
import com.vanwaaij.dunlin.backend.rust.CoreStatus
import com.vanwaaij.dunlin.backend.rust.RustDiagnostics
import com.vanwaaij.dunlin.domain.AudioCacheSettings
import com.vanwaaij.dunlin.domain.AudioCacheUsage
import com.vanwaaij.dunlin.domain.ByteFormat
import com.vanwaaij.dunlin.domain.LoginStatus
import com.vanwaaij.dunlin.domain.NetworkStats
import com.vanwaaij.dunlin.images.ImageCounters
import com.vanwaaij.dunlin.notify.NotificationAccess
import com.vanwaaij.dunlin.notify.NotificationPermission
import com.vanwaaij.dunlin.notify.SystemSettingsLinks
import com.vanwaaij.dunlin.playback.PlaybackReport

/**
 * What Settings > Diagnostics shows, and what the "Copy diagnostics" button puts on the
 * clipboard. Plain strings and nothing else: it has to be readable in a chat message from
 * the owner when something on his phone does not work and this build is not in front of
 * anyone.
 *
 * **What is deliberately not in here**: a token, a URL with a code in it, an email, a user
 * name, a track title, a playlist id. The sign-in state is a state and not a user
 * ([describe]); the only identifier is the short hash in [account], which is enough to say
 * "the same account as yesterday" and not enough to say who it is.
 */
data class Diagnostics(
    val requested: BackendChoice,
    val active: BackendChoice,
    val buildType: String,
    val versionName: String,
    val libraryLoad: String,
    val coreVersion: String,
    val core: String,
    val library: String,
    val loginState: String,
    val account: String,
    val lastError: String?,
    val audioSink: String,
    /**
     * "Network: 3 stall(s), 11.2 s waited; Audio: 0 underrun(s)" — the two possible
     * causes of the owner's "it stops for a brief second" report (D17/phase 22a), side
     * by side so one drive answers which it was. `network` is the Rust engine's own
     * counter since the player started; the underrun half is [AudioSinkReport]'s, which
     * already existed for this screen.
     */
    val buffering: String = bufferingLine(NetworkStats(0, 0)),
    /**
     * "on, 1.2 GB, 87 tracks, 41 hits / 12 misses" or "off" (D17/phase 22b) — the local
     * track cache next to the network/audio lines above, since all three are about why
     * (or whether) playback needed the network.
     */
    val audioCache: String = audioCacheLine(AudioCacheSettings(), AudioCacheUsage()),
    /** The cover loader's counters; see `images/ImageCounters`. */
    val covers: String = "no covers loaded yet",
    /** `running / foreground`, `running / background` or `not running`. */
    val service: String = "not running",
    val controller: String = "not connected",
    val notifications: String = "unknown",
    val cpuLock: String = "not held",
    val wifiLock: String = "not held",
    val battery: String = "unknown",
    /** Why playback last stopped, in the words of `playback/StopReason`. */
    val lastStop: String? = null,
    val errors: List<String> = emptyList(),
) {
    /** One line per fact, then the error log: what gets copied to the clipboard. */
    fun asText(): String = buildString {
        appendLine("Dunlin Android diagnostics")
        appendLine("build:         $versionName ($buildType)")
        appendLine("backend asked: ${requested.id}")
        appendLine("backend live:  ${active.id}")
        appendLine("native lib:    $libraryLoad")
        appendLine("core:          $core")
        appendLine("core version:  $coreVersion")
        appendLine("library load:  $library")
        appendLine("login:         $loginState $account".trimEnd())
        appendLine("audio sink:    $audioSink")
        appendLine("buffering:     $buffering")
        appendLine("cache:         $audioCache")
        appendLine("covers:        $covers")
        appendLine("service:       $service")
        appendLine("controller:    $controller")
        appendLine("notifications: $notifications")
        appendLine("wake lock:     $cpuLock")
        appendLine("wifi lock:     $wifiLock")
        appendLine("battery:       $battery")
        appendLine("last stop:     ${lastStop ?: "nothing has stopped yet"}")
        appendLine("last error:    ${lastError ?: "none"}")
        if (errors.isNotEmpty()) {
            appendLine("recent core errors (newest first, max ${CoreErrors.LIMIT}):")
            errors.forEach { appendLine("  - $it") }
        }
    }

    companion object {

        fun of(
            requested: BackendChoice,
            active: BackendChoice,
            core: CoreStatus = CoreStatus.NotStarted,
            login: LoginStatus = LoginStatus.LoggedOut,
            library: String = "not loaded yet",
            notifications: NotificationAccess = NotificationAccess.NotAsked,
            batteryExempt: Boolean = false,
            network: NetworkStats = NetworkStats(0, 0),
            audioCache: AudioCacheSettings = AudioCacheSettings(),
            audioCacheUsage: AudioCacheUsage = AudioCacheUsage(),
        ): Diagnostics = Diagnostics(
            requested = requested,
            active = active,
            buildType = BuildConfig.BUILD_TYPE,
            versionName = BuildConfig.VERSION_NAME,
            libraryLoad = RustDiagnostics.libraryLoad(),
            coreVersion = RustDiagnostics.coreVersion(),
            core = core.describe(),
            library = library,
            loginState = login.describe(),
            account = login.account(),
            lastError = RustDiagnostics.lastError(),
            audioSink = AudioSinkReport.describe(),
            buffering = bufferingLine(network),
            audioCache = audioCacheLine(audioCache, audioCacheUsage),
            covers = ImageCounters.describe(),
            service = PlaybackReport.serviceLine(),
            controller = PlaybackReport.controller,
            notifications = NotificationPermission.describe(notifications),
            cpuLock = PlaybackReport.cpuLock,
            wifiLock = PlaybackReport.wifiLock,
            battery = SystemSettingsLinks.describeBattery(batteryExempt),
            lastStop = PlaybackReport.lastStop,
            errors = CoreErrors.recent(),
        )

        /** The core's build, as one line. The message of a failure is the whole point. */
        fun CoreStatus.describe(): String = when (this) {
            CoreStatus.NotStarted -> "not started (this build runs a fake backend)"
            CoreStatus.Loading -> "starting…"
            is CoreStatus.Ready -> kind
            is CoreStatus.Failed -> "FAILED: $message"
        }

        /** The state, never the user. */
        fun LoginStatus.describe(): String = when (this) {
            LoginStatus.LoggedOut -> "signed out"
            is LoginStatus.AwaitingBrowser -> "waiting for the browser redirect"
            is LoginStatus.AwaitingDeviceCode -> "waiting for the device code to be approved"
            is LoginStatus.LoggedIn -> "signed in"
            is LoginStatus.Failed -> "failed: $reason"
        }

        /**
         * A four-character hash of the user name, so two diagnostics blocks can be told
         * apart without either naming an account. Not a secret and not reversible to
         * anything useful; it exists because "is this the same account?" is a real question
         * and "what is your TIDAL email" is not one this app should answer.
         */
        fun LoginStatus.account(): String = when (this) {
            is LoginStatus.LoggedIn -> "(account %04x)".format(user.hashCode() and 0xFFFF)
            else -> ""
        }
    }
}

/**
 * "Network: 3 stall(s), 11.2 s waited; Audio: 0 underrun(s)" — see [Diagnostics.buffering].
 * A top-level function (rather than inside the class) so it can be [Diagnostics.buffering]'s
 * own default-parameter expression.
 */
private fun bufferingLine(network: NetworkStats): String {
    val waitedSecs = network.waitedMs / 1_000.0
    return "Network: ${network.stalls} stall(s), ${"%.1f".format(waitedSecs)} s waited; " +
        "Audio: ${AudioSinkReport.underrunCount()} underrun(s)"
}

/**
 * "on, 1.2 GB, 87 tracks, 41 hits / 12 misses" or "off" — see [Diagnostics.audioCache].
 * A top-level function for the same reason [bufferingLine] is one.
 */
private fun audioCacheLine(settings: AudioCacheSettings, usage: AudioCacheUsage): String =
    if (!settings.enabled) {
        "off"
    } else {
        "on, ${ByteFormat.human(usage.usageBytes)}, ${usage.entryCount} tracks, " +
            "${usage.hits} hits / ${usage.misses} misses"
    }
