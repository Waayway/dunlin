package com.vanwaaij.dunlin.ui.feedback

/**
 * Lets the same sentence through once per [windowMs].
 *
 * Why it is needed: one tap can fail in two places at once (the same track is a row in
 * Collection and the row in the queue), a list of forty rows can be swept with one finger,
 * and the snackbar host shows messages one after another — so without this, a flaky
 * connection buries the phone under identical cards the user has to dismiss one by one.
 *
 * Deliberately keyed on the finished message rather than on the action: two different
 * tracks refused for the same reason are two different sentences and both are worth
 * showing, while the same track refused twice is one piece of news.
 *
 * Not thread-safe: [ActionFeedback] owns the one instance and synchronises on it.
 */
class ActionDedup(private val windowMs: Long = WINDOW_MS) {

    private val shownAt = HashMap<String, Long>()

    /** How many messages are still remembered. Exists so a test can see the pruning. */
    val remembered: Int get() = shownAt.size

    /** True when [message] should be shown now; records it when it is. */
    fun admits(message: String, nowMs: Long): Boolean {
        val last = shownAt[message]
        if (last != null && nowMs - last in 0 until windowMs) return false
        // Pruning here and not on a timer: the map is only ever touched by a failure, and
        // a user who sees no failures should not be paying for a cleanup.
        shownAt.entries.removeAll { nowMs - it.value >= windowMs }
        shownAt[message] = nowMs
        return true
    }

    companion object {
        /** The brief's window: long enough to swallow a sweep, short enough that a
         *  deliberate second tap a few seconds later is answered. */
        const val WINDOW_MS: Long = 3_000L
    }
}
