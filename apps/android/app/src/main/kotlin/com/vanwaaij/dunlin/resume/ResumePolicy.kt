package com.vanwaaij.dunlin.resume

/**
 * Everything the decision depends on, as values. [forPlayback] is false when Media3 calls
 * `onPlaybackResumption` to build the system's resumption notification after a reboot —
 * that pass must never start audio.
 */
data class ResumeInputs(
    val settings: ResumeSettings,
    val stored: ResumeSession?,
    val nowEpochMs: Long,
    val canTakeAudioFocus: Boolean,
    val inCall: Boolean,
    val forPlayback: Boolean,
    /** The most recent track from `Backend.history()`, used only when nothing is stored. */
    val history: ResumeTrack? = null,
    val historyAtEpochMs: Long = 0,
    /** True when the user's favourites list is non-empty, for the shuffle fallback. */
    val hasFavorites: Boolean = true,
    /**
     * False while nobody is signed in. Nothing can be resumed without an account — not
     * even the stored queue, whose stream URLs need a session — so this is checked before
     * anything else, including before audio focus is asked for.
     */
    val signedIn: Boolean = true,
)

/**
 * The one place that decides whether a resume request starts music. A pure function, so
 * every row of the table below is a JVM test and the owner can be told *why* his car did
 * or did not start playing.
 *
 * The order matters and is deliberate:
 *
 * | # | condition | decision |
 * |---|---|---|
 * | 0 | nobody is signed in | RestorePaused(null) — "Nothing to resume: sign in" |
 * | 1 | the request is only for the resumption notification (`forPlayback == false`) | RestorePaused, or Nothing when nothing is stored |
 * | 2 | a phone call is active | RestorePaused |
 * | 3 | audio focus cannot be taken | RestorePaused |
 * | 4 | nothing stored, history has a track inside the window | Play(HistoryTrack) |
 * | 5 | nothing stored, the chosen fallback needs no stored session | Play(ChosenPlaylist / ShuffleFavorites) |
 * | 6 | nothing stored at all | RestorePaused(null) — the explanatory notification |
 * | 7 | stored, but the last listen is outside the "within N hours" window | RestorePaused(stored) |
 * | 8 | stored, by the "What to resume" choice | Play(…) |
 *
 * Note what is *not* here: Android Auto connecting is not an input. The app never starts
 * playback on its own — a request has to arrive first
 * (developer.android.com/training/cars/media/enable-playback).
 */
object ResumePolicy {

    fun decide(inputs: ResumeInputs): ResumeDecision {
        val stored = inputs.stored
        val storedTarget = stored?.let { ResumeTarget.StoredSession(it) }

        // Before everything, including audio focus: a signed-out app has no stream for any
        // track, so taking focus from whatever is playing would silence the car for nothing.
        if (!inputs.signedIn) return ResumeDecision.RestorePaused(null, NOT_SIGNED_IN)

        if (!inputs.forPlayback) {
            return if (storedTarget == null) {
                ResumeDecision.Nothing("nothing stored, and this request only builds the resumption notification")
            } else {
                ResumeDecision.RestorePaused(
                    storedTarget,
                    "request is for the resumption notification, not for playback",
                )
            }
        }
        if (inputs.inCall) {
            return ResumeDecision.RestorePaused(storedTarget, "a phone call is in progress")
        }
        if (!inputs.canTakeAudioFocus) {
            return ResumeDecision.RestorePaused(storedTarget, "another app holds audio focus")
        }

        if (stored == null) return withoutStoredSession(inputs)

        val window = inputs.settings.withinHours
        if (window > 0) {
            val ageMs = inputs.nowEpochMs - stored.lastPlayedAtEpochMs
            if (ageMs > window * HOUR_MS) {
                return ResumeDecision.RestorePaused(
                    storedTarget,
                    "last listened ${describeAge(ageMs)} ago, outside the ${window}h window",
                )
            }
        }

        val fade = inputs.settings.fadeSeconds
        val title = stored.current?.title ?: "the stored queue"
        return when (inputs.settings.choice) {
            ResumeChoice.WhereILeftOff -> ResumeDecision.Play(
                ResumeTarget.StoredSession(stored),
                fade,
                "resuming \"$title\" at ${describePosition(stored.positionMs)}",
            )

            ResumeChoice.ContextFromStart -> {
                val context = stored.context
                if (context.kind == ResumeContextKind.Album || context.kind == ResumeContextKind.Playlist) {
                    ResumeDecision.Play(
                        ResumeTarget.ContextFromStart(context),
                        fade,
                        "playing ${context.kind.name.lowercase()} \"${context.label}\" from the beginning",
                    )
                } else {
                    ResumeDecision.Play(
                        ResumeTarget.StoredSession(stored),
                        fade,
                        "no album or playlist was stored, so resuming \"$title\" instead",
                    )
                }
            }

            ResumeChoice.ChosenPlaylist -> {
                val id = inputs.settings.playlistId
                if (id.isNotBlank()) {
                    ResumeDecision.Play(ResumeTarget.ChosenPlaylist(id), fade, "playing the chosen playlist")
                } else {
                    ResumeDecision.Play(
                        ResumeTarget.StoredSession(stored),
                        fade,
                        "no playlist chosen yet, so resuming \"$title\" instead",
                    )
                }
            }

            ResumeChoice.ShuffleFavorites -> if (inputs.hasFavorites) {
                ResumeDecision.Play(ResumeTarget.ShuffleFavorites, fade, "shuffling favourites")
            } else {
                ResumeDecision.Play(
                    ResumeTarget.StoredSession(stored),
                    fade,
                    "no favourites yet, so resuming \"$title\" instead",
                )
            }

            ResumeChoice.RadioFromLastTrack -> {
                val track = stored.current
                if (track == null) {
                    ResumeDecision.Play(ResumeTarget.StoredSession(stored), fade, "resuming the stored queue")
                } else {
                    ResumeDecision.Play(
                        ResumeTarget.RadioFromTrack(track.trackId, track.artistId),
                        fade,
                        "radio from \"${track.title}\"",
                    )
                }
            }
        }
    }

    /** Fresh install, cleared data, or an explicit "Clear listening state". */
    private fun withoutStoredSession(inputs: ResumeInputs): ResumeDecision {
        val fade = inputs.settings.fadeSeconds
        val window = inputs.settings.withinHours
        val history = inputs.history
        if (history != null) {
            val ageMs = inputs.nowEpochMs - inputs.historyAtEpochMs
            if (window == 0 || ageMs <= window * HOUR_MS) {
                return ResumeDecision.Play(
                    ResumeTarget.HistoryTrack(history),
                    fade,
                    "nothing stored; playing \"${history.title}\" from the listening history",
                )
            }
        }
        return when {
            inputs.settings.choice == ResumeChoice.ChosenPlaylist && inputs.settings.playlistId.isNotBlank() ->
                ResumeDecision.Play(
                    ResumeTarget.ChosenPlaylist(inputs.settings.playlistId),
                    fade,
                    "nothing stored; playing the chosen playlist",
                )

            inputs.settings.choice == ResumeChoice.ShuffleFavorites && inputs.hasFavorites ->
                ResumeDecision.Play(
                    ResumeTarget.ShuffleFavorites,
                    fade,
                    "nothing stored; shuffling favourites",
                )

            else -> ResumeDecision.RestorePaused(null, NOTHING_STORED)
        }
    }

    /** The notification text for the "nothing to resume yet" case. */
    const val NOTHING_STORED = "Nothing to resume yet: pick something to play"

    /**
     * The same, for a signed-out app. Said in the notification, in the resume log and on
     * the Settings line, so the three places cannot disagree about why the car is silent.
     */
    const val NOT_SIGNED_IN = "Nothing to resume: sign in"

    private const val HOUR_MS = 3_600_000L

    private fun describeAge(ms: Long): String {
        val minutes = ms / 60_000L
        return when {
            minutes < 60 -> "$minutes min"
            minutes < 60 * 48 -> "${minutes / 60} h"
            else -> "${minutes / (60 * 24)} days"
        }
    }

    private fun describePosition(ms: Long): String {
        val totalSeconds = ms / 1000L
        return "${totalSeconds / 60}:${(totalSeconds % 60).toString().padStart(2, '0')}"
    }
}
