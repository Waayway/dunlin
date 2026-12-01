package com.vanwaaij.dunlin.ui.feedback

import androidx.compose.runtime.Stable
import kotlinx.coroutines.channels.BufferOverflow
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.receiveAsFlow

/**
 * The one route from "the backend refused" to "the user knows".
 *
 * One instance per process ([com.vanwaaij.dunlin.di.AppContainer]), because the snackbar
 * host is also one per process: a holder per screen would mean a message queued by the
 * album page disappearing when the user navigates away before it was drawn, which is the
 * class of bug this phase is about.
 *
 * [failed] does three things, in this order and always all three:
 *
 * 1. **logs** the full cause under `DunlinAction` — before the de-duplication, so a log
 *    the owner sends back has every attempt in it even when the screen showed one card;
 * 2. **words** the sentence ([ActionMessages]) — the only place that wording exists;
 * 3. **queues** it for the snackbar, unless the same sentence was shown less than
 *    [ActionDedup.WINDOW_MS] ago.
 *
 * A [Channel] and not a `StateFlow`: two different failures must both be shown, one after
 * the other, and a state holder would drop the first the moment the second arrived. It is
 * conflation-free, buffered, and [kotlinx.coroutines.channels.Channel.trySend] never
 * suspends — so [failed] can be called from a coroutine, from a collector or from the main
 * thread without anyone taking a `suspend` on it.
 */
@Stable
class ActionFeedback(
    private val log: ActionLog = ActionLog.None,
    private val clock: () -> Long = System::currentTimeMillis,
    private val dedup: ActionDedup = ActionDedup(),
) {

    private val channel = Channel<ActionNotice>(
        capacity = CAPACITY,
        // A phone that has queued sixteen unread failures has bigger problems than the
        // seventeenth; dropping the newest keeps the oldest, which is the one that
        // explains what started it.
        onBufferOverflow = BufferOverflow.DROP_LATEST,
    )

    /** What the snackbar host collects. One collector, in the shell. */
    val notices: Flow<ActionNotice> = channel.receiveAsFlow()

    /**
     * Report a refused action.
     *
     * @param subject the title to quote ("Static Bloom"); null falls back to
     *   [UserAction.subjectFallback].
     * @param subjectId the track id, for the log line only. No other id is ever logged.
     * @param retry what the Retry button does. Ignored for an action that is not
     *   idempotent, so a refused "add to queue" can never be turned into two adds.
     */
    fun failed(
        action: UserAction,
        reason: String,
        subject: String? = null,
        subjectId: String? = null,
        retry: (() -> Unit)? = null,
    ) {
        log.log(ActionLogLines.failure(action, subjectId, reason))
        val message = ActionMessages.failure(action, reason, subject)
        val admitted = synchronized(dedup) { dedup.admits(message, clock()) }
        if (!admitted) return
        channel.trySend(ActionNotice(message, action, retry?.takeIf { action.idempotent }))
    }

    private companion object {
        const val CAPACITY = 16
    }
}
