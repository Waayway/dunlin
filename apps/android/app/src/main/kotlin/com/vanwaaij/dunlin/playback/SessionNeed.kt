package com.vanwaaij.dunlin.playback

import com.vanwaaij.dunlin.domain.PlaybackStatus
import com.vanwaaij.dunlin.domain.PlayerState

/** What the media session service is needed for, as far as the player's state says. */
enum class SessionNeed {
    /** Sound is being made (or is about to be): the service must be running and foreground. */
    Playing,

    /** Not playing, but there is a queue or a current track: keep the session, no foreground. */
    Holding,

    /** Nothing playing and nothing queued: the session has nothing to be. */
    Nothing,
}

/**
 * When the app needs `PlaybackService` running, decided from `Backend.playerState` alone.
 *
 * This is the whole fix for "playback stops a few seconds after switching to another app".
 * Before this phase nothing started the service except the "Test resume now" button: the UI
 * played through `Backend` -> the Rust core -> `AudioTrackSink`, so the process had no
 * foreground service and Android froze it as soon as it went to the background. Sound was
 * coming out of a process the system believed to be idle.
 *
 * [Holding] is a separate answer from [Nothing] for the reason the service's ten-minute
 * idle rule exists: a queue paused mid-album is exactly the state Android Auto resumes
 * from, so it keeps the session (and the controller) while releasing the foreground claim.
 *
 * Pure, one row per rule in `ServiceDecisionsTest`.
 */
object ServiceDecisions {

    fun needFor(state: PlayerState): SessionNeed = when {
        state.status == PlaybackStatus.Playing || state.status == PlaybackStatus.Buffering ->
            SessionNeed.Playing

        state.current != null || state.userQueue.isNotEmpty() || state.contextQueue.isNotEmpty() ->
            SessionNeed.Holding

        else -> SessionNeed.Nothing
    }

    /**
     * Whether the service has to be *started* for this need. Only [SessionNeed.Playing]
     * starts it: starting a foreground service for a paused, never-played queue would put
     * a notification on the phone for something the user has not asked to hear.
     */
    fun startsService(need: SessionNeed): Boolean = need == SessionNeed.Playing

    /**
     * Whether a connected controller may be let go. [SessionNeed.Holding] keeps it, so that
     * the session the car talks to stays alive with its queue.
     */
    fun releasesController(need: SessionNeed): Boolean = need == SessionNeed.Nothing

    /** Whether the CPU and Wi-Fi locks should be held. */
    fun holdsWakeLocks(need: SessionNeed): Boolean = need == SessionNeed.Playing
}
