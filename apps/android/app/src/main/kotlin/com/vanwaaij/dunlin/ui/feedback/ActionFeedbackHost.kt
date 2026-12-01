package com.vanwaaij.dunlin.ui.feedback

import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.SnackbarResult
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect

/**
 * Drains [ActionFeedback] into the app's one [SnackbarHostState].
 *
 * It belongs in the shell and nowhere else: `showSnackbar` suspends until the card is
 * dismissed, so one collector is what makes two failures queue instead of overwrite, and a
 * second collector on a screen would race it for the same message.
 *
 * The Retry label is shown exactly when the notice carries something to retry, which
 * [ActionFeedback] only allows for an idempotent action.
 */
@Composable
fun ActionFeedbackHost(feedback: ActionFeedback, snackbar: SnackbarHostState) {
    LaunchedEffect(feedback, snackbar) {
        feedback.notices.collect { notice ->
            val result = snackbar.showSnackbar(
                message = notice.message,
                actionLabel = notice.retry?.let { RETRY_LABEL },
                withDismissAction = notice.retry == null,
                // A failure the user has to be able to read and act on, not a confirmation.
                duration = SnackbarDuration.Long,
            )
            if (result == SnackbarResult.ActionPerformed) notice.retry?.invoke()
        }
    }
}

/** The one spelling of the button. */
const val RETRY_LABEL: String = "Retry"
