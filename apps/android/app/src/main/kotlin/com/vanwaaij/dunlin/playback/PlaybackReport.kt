package com.vanwaaij.dunlin.playback

/**
 * The six lines Diagnostics shows about the media session service, written down by the
 * pieces that know them and read by the Settings screen.
 *
 * Process-wide, like `audio/AudioSinkReport` and `images/ImageCounters`, and for the same
 * reason: the service, the controller link and the wake locks are owned by three different
 * objects, none of which a screen holds a reference to, and the owner reads these after
 * something went wrong rather than while watching them.
 *
 * Every field is a short string and none of them carries a track title, an id or a URL.
 */
object PlaybackReport {

    /** Set by `PlaybackService` in `onCreate` / `onDestroy`. */
    @Volatile
    var service: String = "not running"

    /** Whether Media3 has taken the foreground claim; see [foregroundLine]. */
    @Volatile
    var startedForeground: Boolean = false

    /** Set by [PlaybackLink]: `connected` / `connecting` / `not connected` / `released`. */
    @Volatile
    var controller: String = "not connected"

    /** The last [SessionNeed] the player's state produced. */
    @Volatile
    var need: SessionNeed = SessionNeed.Nothing

    @Volatile
    var cpuLock: String = "not held"

    @Volatile
    var wifiLock: String = "not held"

    /** The last stop, with its reason, or null while nothing has stopped yet. */
    @Volatile
    var lastStop: String? = null

    fun stopped(reason: StopReason, detail: String? = null) {
        lastStop = reason.description + (detail?.let { ": $it" } ?: "")
        ServiceLog.stopped(reason, detail)
    }

    /** `running / foreground` or `running / background`, as the brief's line asks. */
    fun serviceLine(): String =
        if (service == "not running") service else "$service / ${foregroundLine()}"

    private fun foregroundLine(): String = if (startedForeground) "foreground" else "background"

    /** For tests: back to a fresh process's values. */
    fun reset() {
        service = "not running"
        startedForeground = false
        controller = "not connected"
        need = SessionNeed.Nothing
        cpuLock = "not held"
        wifiLock = "not held"
        lastStop = null
    }
}
