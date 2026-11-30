package com.vanwaaij.dunlin.resume

/** What [ResumeWriteDecider] says to do with one [ResumeSession] observation. */
sealed interface ResumeWrite {

    /** Write the whole queue snapshot: the queue, the item, the context, the modes. */
    data class Session(val session: ResumeSession, val reason: String) : ResumeWrite

    /** Write only the few bytes of the position file. */
    data class Position(val positionMs: Long, val atEpochMs: Long) : ResumeWrite

    /** Nothing changed that is worth a write. */
    data object Nothing : ResumeWrite
}

/**
 * When to write, decided as a pure function so the policy is tested rather than observed.
 *
 * The rules the brief fixes:
 * - the heavy snapshot is written on a track change, a play/pause, a queue edit and a
 *   shuffle/repeat change — never on a plain position tick;
 * - the position is written at most every [POSITION_INTERVAL_MS] while playing;
 * - **the store is never cleared or emptied by playback itself.** When the queue runs out
 *   the backend goes Idle with no current track, and that observation writes nothing: the
 *   last real session stays on disk so a resume request still has something to resume.
 */
class ResumeWriteDecider(private val positionIntervalMs: Long = POSITION_INTERVAL_MS) {

    fun decide(
        previous: ResumeSession?,
        next: ResumeSession?,
        isPlaying: Boolean,
        lastPositionWriteAtMs: Long,
        nowMs: Long,
    ): ResumeWrite {
        // Idle with nothing loaded, or a queue that just ran dry: keep what is stored.
        if (next == null || next.isEmpty) return ResumeWrite.Nothing
        if (previous == null) return ResumeWrite.Session(next, "first track of this session")

        val reason = changeReason(previous, next)
        if (reason != null) return ResumeWrite.Session(next, reason)

        if (isPlaying && nowMs - lastPositionWriteAtMs >= positionIntervalMs) {
            return ResumeWrite.Position(next.positionMs, next.lastPlayedAtEpochMs)
        }
        return ResumeWrite.Nothing
    }

    private fun changeReason(previous: ResumeSession, next: ResumeSession): String? = when {
        previous.current?.trackId != next.current?.trackId -> "track changed"
        previous.queue.size != next.queue.size -> "queue edited"
        previous.queue.map { it.trackId } != next.queue.map { it.trackId } -> "queue reordered"
        previous.shuffle != next.shuffle -> "shuffle changed"
        previous.repeat != next.repeat -> "repeat changed"
        previous.context != next.context -> "context changed"
        else -> null
    }

    companion object {
        /** The brief's five seconds. Cheap: it is a two-line file. */
        const val POSITION_INTERVAL_MS = 5_000L
    }
}
