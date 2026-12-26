package com.vanwaaij.dunlin.ui.feedback

/**
 * Every action the user can start that the backend may refuse.
 *
 * It is a closed list on purpose: an action that is not in it is an action nobody decided
 * the wording, the retry rule and the log line for — which is the state this phase started
 * from, where a refused like showed nothing at all.
 *
 * @param phrase the verb in `Couldn't <phrase> …`. **Null means the backend's own sentence
 *   is already what the user should read** and is shown unchanged: `play` answers with
 *   "Nothing to play" or with [com.vanwaaij.dunlin.domain.AiFilter.BLOCKED_MESSAGE], and
 *   "Couldn't play: AI tracks are off: turn on to play" is two sentences wearing one hat.
 * @param tail what the subject belongs to, for the kinds where the verb alone is ambiguous
 *   (`add "X" to your albums`), mirroring the desktop's `favorite_message.rs`.
 * @param subjectFallback stands in for a title the call site has not got; null means this
 *   action has no subject at all (loading the favourites is about no one track).
 * @param idempotent whether doing it twice is the same as doing it once. It is the whole
 *   of the Retry rule: a refused like may be retried, a refused "add to queue" may not,
 *   because the first call may have appended before the failure was reported.
 */
enum class UserAction(
    val phrase: String?,
    val tail: String = "",
    val subjectFallback: String? = null,
    val idempotent: Boolean = true,
) {
    LikeTrack(phrase = "like", subjectFallback = "this track"),
    UnlikeTrack(phrase = "unlike", subjectFallback = "this track"),

    /** The favourite id set itself, which every heart in the app is drawn from. */
    LoadFavorites(phrase = "load your favourites"),

    Play(phrase = null),
    PlayPause(phrase = null),
    Skip(phrase = null),
    Seek(phrase = null),

    /** Appends to the user queue: a second call adds the tracks a second time. */
    Enqueue(phrase = null, idempotent = false),

    /** "Play next" in the track menu: same reasoning as [Enqueue]. */
    PlayNext(phrase = null, idempotent = false),

    /** "Add to playlist" in the track menu: a second call adds the track twice. */
    AddToPlaylist(phrase = "add", tail = "to that playlist", subjectFallback = "that track", idempotent = false),

    /** The entry is identified by id, but a retry after a partial failure is a guess. */
    RemoveFromQueue(phrase = null, idempotent = false),

    /** Tapping a queue row: same reasoning as [RemoveFromQueue], a retry is a guess. */
    JumpInQueue(phrase = null, idempotent = false),

    /** The "Clear" on "Next in queue": idempotent, an empty queue clears to the same thing. */
    ClearUserQueue(phrase = "clear the next tracks"),

    SetShuffle(phrase = null),
    SetRepeat(phrase = null),
    SetVolume(phrase = null),
    SetSleepTimer(phrase = null),

    /** Settings > "Allow AI-generated tracks": a write that reaches the core. */
    SetAiFilter(phrase = "apply the AI-track setting"),

    /** Settings > "Read-ahead" (D17/phase 22a): a write that reaches the core. */
    SetBufferAhead(phrase = "apply the read-ahead setting"),

    /** Settings > "Streaming quality" (F-2): a write that reaches the core. */
    SetQuality(phrase = "apply the streaming quality setting"),

    /** Settings > "Autoplay" (phase 25/D18): a write that reaches the core. */
    SetAutoplay(phrase = "apply the autoplay setting"),

    /** Settings > "Keep played tracks" (D17/phase 22b): a write that reaches the core. */
    SetAudioCache(phrase = "apply the local track cache setting"),

    /** Settings > "Clear audio cache" (D17/phase 22b). */
    ClearAudioCache(phrase = "clear the local track cache"),

    /** Settings > "Crossfade" (F-24): a write that reaches the core. */
    SetCrossfade(phrase = "apply the crossfade setting"),

    /** Settings > "Playback speed" (F-24): a write that reaches the core. */
    SetSpeed(phrase = "change the playback speed"),

    /**
     * Settings > Equalizer: a curve, a preset, the pre-amp or the headroom switch. One
     * action for all of them — a drag sends many writes and a per-control sentence would
     * mean five near-identical strings for one failure the owner cannot act on
     * differently. Idempotent: the write is the whole settings record, so sending it again
     * is sending the same thing.
     */
    SetEqualizer(phrase = "change the equalizer"),

    /** "Use a separate EQ for <output>": creates that output's own profile. */
    CreateOutputProfile(phrase = "give", tail = "its own EQ", subjectFallback = "that output"),

    /** "Use the default EQ for <output>", and the Remove buttons in the outputs list. */
    RemoveOutputProfile(phrase = "put", tail = "back on the default EQ", subjectFallback = "that output"),
    ;

    companion object {
        /** The heart's two directions, so no call site writes the `if` itself. */
        fun favorite(adding: Boolean): UserAction = if (adding) LikeTrack else UnlikeTrack
    }
}
