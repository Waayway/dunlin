package com.vanwaaij.dunlin.ui.feedback

/**
 * One thing to tell the user, already worded. The snackbar host draws it and nothing else
 * decides what it says.
 *
 * [retry] is null when the action is not idempotent ([UserAction.idempotent]) or when the
 * call site has nothing to repeat; the host shows the Retry button exactly when it is set.
 */
data class ActionNotice(
    val message: String,
    val action: UserAction,
    val retry: (() -> Unit)? = null,
)
