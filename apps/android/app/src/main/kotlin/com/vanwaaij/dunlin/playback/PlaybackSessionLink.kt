package com.vanwaaij.dunlin.playback

/** Where the app's own `MediaController` is. */
enum class ControllerPhase { Idle, Connecting, Connected }

/**
 * Keeps `PlaybackService` running and a `MediaController` connected to it for exactly as
 * long as playback needs it.
 *
 * **Why a controller at all, when the app plays through `Backend` and not through the
 * session?** Because of what Media3 does with one. Reading
 * `androidx.media3.session.MediaNotificationManager` (1.9.4):
 *
 * - `MediaSessionService.addSession(session)` makes the notification manager build its
 *   *own* internal `MediaController` for that session.
 * - Every player event (`EVENT_PLAY_WHEN_READY_CHANGED`, `EVENT_PLAYBACK_STATE_CHANGED`,
 *   `EVENT_MEDIA_METADATA_CHANGED`, `EVENT_TIMELINE_CHANGED`) makes it ask
 *   `shouldRunInForeground`, which is true only when a **connected** controller reports
 *   `playWhenReady` with state `READY` or `BUFFERING`.
 * - When that is true, `MediaNotificationManager.startForeground` calls
 *   `ContextCompat.startForegroundService` and then `Util.setForegroundServiceNotification`
 *   (i.e. `Service.startForeground`, type `mediaPlayback`) in the same method.
 *
 * So the notification, the foreground claim and therefore the process surviving the
 * background all hang off a session that a controller is connected to — and nothing in the
 * app ever connected one. That is the bug.
 *
 * The state machine is tiny and all of it is here, with no Android in it:
 *
 * | need | phase before | what happens |
 * | --- | --- | --- |
 * | `Playing` | `Idle` | start the service, then connect — once |
 * | `Playing` | `Connecting`/`Connected` | nothing: no second service start, no second controller |
 * | `Holding` | anything | nothing: the paused queue is what the car resumes from |
 * | `Nothing` | `Connected`/`Connecting` | release the controller |
 * | a failed connect | `Connecting` | back to `Idle`, so the next play tries again |
 */
class PlaybackSessionLink(
    private val connector: SessionConnector,
    private val log: (String) -> Unit = {},
) {

    var phase: ControllerPhase = ControllerPhase.Idle
        private set

    /** How many times the service has been asked to start; the tests assert on it. */
    var serviceStarts: Int = 0
        private set

    /**
     * Drives the link from one [SessionNeed]. Suspends while connecting, which is why the
     * caller is a coroutine collecting `Backend.playerState` and not a listener: two
     * overlapping connects would mean two controllers.
     */
    suspend fun onNeed(need: SessionNeed) {
        when {
            ServiceDecisions.startsService(need) -> ensureConnected()
            ServiceDecisions.releasesController(need) -> releaseIfAny()
            else -> Unit
        }
    }

    private suspend fun ensureConnected() {
        if (phase != ControllerPhase.Idle) return
        phase = ControllerPhase.Connecting
        serviceStarts++
        log("service: starting for playback (foreground service, mediaPlayback)")
        connector.startService()
        val connected = connector.connect()
        phase = if (connected) ControllerPhase.Connected else ControllerPhase.Idle
        log(
            if (connected) "controller: connected to the media session"
            else "controller: FAILED to connect; the notification will not appear",
        )
    }

    private fun releaseIfAny() {
        if (phase == ControllerPhase.Idle) return
        phase = ControllerPhase.Idle
        log("controller: released (nothing playing and nothing queued)")
        connector.release()
    }

    /** Process teardown. Releases whatever is held without logging a reason that is not one. */
    fun shutdown() {
        if (phase != ControllerPhase.Idle) connector.release()
        phase = ControllerPhase.Idle
    }

    /** The Diagnostics line: `connected` / `connecting` / `not connected`. */
    fun describe(): String = when (phase) {
        ControllerPhase.Idle -> if (serviceStarts == 0) "not connected" else "released"
        ControllerPhase.Connecting -> "connecting"
        ControllerPhase.Connected -> "connected"
    }
}
