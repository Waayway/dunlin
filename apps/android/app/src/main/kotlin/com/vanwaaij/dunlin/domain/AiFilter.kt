package com.vanwaaij.dunlin.domain

/** Where a list of tracks is about to be shown. The AI filter treats these differently. */
enum class AiContext {
    /** Album, playlist, favorites, history, queue, radio: playable lists. */
    Playable,

    /** Home shelves and anything Dunlin recommends itself. */
    Recommendation,

    /** Search results: AI tracks stay visible, badged and not playable. */
    Search,
}

/** What the UI should do with one AI-tagged track. */
enum class AiDecision {
    /** Not AI-tagged, or AI tracks are allowed: behaves like any other track. */
    Allow,

    /** Shown, badged, tapping it explains why it will not play. */
    ShowBlocked,

    /** Not shown at all. */
    Hide,
}

/**
 * Decision D4, in one pure function so the fake backend, the real backend and the UI can
 * never drift apart.
 *
 * With "Allow AI-generated tracks" OFF:
 * - AI-tagged tracks do not play and are dropped from recommendation shelves and radio;
 * - search still returns them, badged, with the message [BLOCKED_MESSAGE]; exact-title
 *   search must find them, which is why [AiContext.Search] never hides anything.
 *
 * Untagged AI tracks are undetectable, so this only ever sees TIDAL's own label.
 */
object AiFilter {

    const val BLOCKED_MESSAGE: String = "AI tracks are off: turn on to play"

    fun decide(track: Track, allowAi: Boolean, context: AiContext): AiDecision = when {
        allowAi || !track.isAiGenerated -> AiDecision.Allow
        context == AiContext.Search -> AiDecision.ShowBlocked
        else -> AiDecision.Hide
    }

    /** Removes what [decide] hides; keeps order. */
    fun visible(tracks: List<Track>, allowAi: Boolean, context: AiContext): List<Track> =
        tracks.filter { decide(it, allowAi, context) != AiDecision.Hide }

    /** The tracks that may actually be sent to the player. */
    fun playable(tracks: List<Track>, allowAi: Boolean): List<Track> =
        tracks.filter { decide(it, allowAi, AiContext.Playable) == AiDecision.Allow }

    fun isBlocked(track: Track, allowAi: Boolean): Boolean =
        decide(track, allowAi, AiContext.Playable) != AiDecision.Allow
}
