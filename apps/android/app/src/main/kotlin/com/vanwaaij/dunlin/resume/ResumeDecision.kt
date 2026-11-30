package com.vanwaaij.dunlin.resume

/** What a resume request should start. */
sealed interface ResumeTarget {

    /** The stored queue, item and position: "where I left off". */
    data class StoredSession(val session: ResumeSession) : ResumeTarget

    /** The album or playlist the stored queue came from, from its first track. */
    data class ContextFromStart(val context: ResumeContext) : ResumeTarget

    data class ChosenPlaylist(val playlistId: String) : ResumeTarget

    data object ShuffleFavorites : ResumeTarget

    /**
     * The app has no radio endpoint; the nearest thing the `Backend` offers is the
     * artist's top tracks, which is what this plays. Said out loud here because the
     * setting is called "Radio from the last track".
     */
    data class RadioFromTrack(val trackId: String, val artistId: String) : ResumeTarget

    /** Nothing was stored, so the backend's listening history supplied a track. */
    data class HistoryTrack(val track: ResumeTrack) : ResumeTarget
}

/**
 * The outcome of [ResumePolicy]. Exactly one of three things happens, and every one of
 * them carries the sentence the "Why did/didn't it start?" log shows.
 */
sealed interface ResumeDecision {

    val reason: String

    /** Start playing [target], fading in over [fadeSeconds] (0 = straight in). */
    data class Play(
        val target: ResumeTarget,
        val fadeSeconds: Int,
        override val reason: String,
    ) : ResumeDecision

    /**
     * Do not play: put the session back in a PAUSED state so Android Auto shows it ready
     * and can ask again with its own play button. [target] is null when there is nothing
     * at all to show, which is when the explanatory notification is posted.
     */
    data class RestorePaused(
        val target: ResumeTarget?,
        override val reason: String,
    ) : ResumeDecision

    /** Leave the session alone entirely. */
    data class Nothing(override val reason: String) : ResumeDecision

    /** One word for the log line and the settings screen. */
    val verdict: String
        get() = when (this) {
            is Play -> "played"
            is RestorePaused -> "restored paused"
            is Nothing -> "did nothing"
        }
}
