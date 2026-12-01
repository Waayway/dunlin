package com.vanwaaij.dunlin.ui.feedback

import com.vanwaaij.dunlin.backend.BackendResult

/**
 * What a user-triggered [BackendResult] is for: `reportFailure` is the only sanctioned way
 * to finish one, and `ActionIgnoredTest` fails the build when a ViewModel calls a
 * `Backend` command without it.
 *
 * Returns true when the call succeeded, so a caller can read it as a condition:
 *
 * ```
 * if (!backend.setFavorite(id, true).reportFailure(feedback, UserAction.LikeTrack)) rollBack()
 * ```
 *
 * [BackendResult.Loading] counts as "not failed and nothing to say" — a suspend call never
 * answers with it, and a flow that does is still working.
 */
fun BackendResult<*>.reportFailure(
    feedback: ActionFeedback,
    action: UserAction,
    subject: String? = null,
    subjectId: String? = null,
    retry: (() -> Unit)? = null,
): Boolean {
    if (this is BackendResult.Failed) {
        feedback.failed(
            action = action,
            reason = message,
            subject = subject,
            subjectId = subjectId,
            retry = retry,
        )
        return false
    }
    return this is BackendResult.Ok
}
