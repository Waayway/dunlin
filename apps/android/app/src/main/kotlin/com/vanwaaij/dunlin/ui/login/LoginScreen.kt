package com.vanwaaij.dunlin.ui.login

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import com.vanwaaij.dunlin.ui.motion.Motion
import com.vanwaaij.dunlin.ui.theme.Dimens

/**
 * The sign-in. The device code is the primary path — it is the one that works when the
 * phone is the awkward device — and "Hi-res sign-in (paste a link)" is the secondary one,
 * exactly the two choices the desktop offers.
 *
 * The look is the rest of the app's: `Dimens` spacing, `MaterialTheme` type and colour, the
 * same `Card`, `Button`, `OutlinedButton` and `HorizontalDivider` vocabulary as Settings.
 * No TIDAL logo and no TIDAL wording beyond naming the service being signed in to; the
 * "unofficial client" line is in the footer, as everywhere else.
 *
 * Accessibility, all of it checked by constraint and not by eye (no screenshot is possible
 * on this host): every control is at least [Dimens.touchTarget] high, the code is announced
 * character by character, the countdown is announced as a sentence, state changes are a
 * polite live region, and the whole column scrolls — which is what keeps a 200% font scale
 * from clipping, since nothing here has a fixed height and no text is truncated.
 */
@Composable
fun LoginScreen(
    state: LoginUiState,
    actions: LoginActions,
    clock: () -> Long,
    modifier: Modifier = Modifier,
    contentPadding: PaddingValues = PaddingValues(),
    /**
     * Why the Rust core is not running, when it is not. It belongs on this screen and not
     * only in Diagnostics: with no core there is nothing to sign in to, so a sign-in button
     * that can only fail would be the app's answer to a broken install.
     */
    coreFailure: String? = null,
    /** Null outside a debug build: Settings has no fake to fall back to there. */
    onUseDemoData: (() -> Unit)? = null,
) {
    Box(modifier.fillMaxSize(), contentAlignment = Alignment.TopCenter) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                // A phone column on a phone, a readable column on a tablet or a car screen.
                .widthIn(max = Dimens.loginColumnMax)
                .verticalScroll(rememberScrollState())
                .padding(contentPadding)
                .padding(Dimens.gutter),
            verticalArrangement = Arrangement.spacedBy(Dimens.gap),
        ) {
            Header()

            if (coreFailure != null) CoreProblem(coreFailure, onUseDemoData)

            AnimatedContent(
                targetState = state,
                transitionSpec = {
                    fadeIn(tween(Motion.LOGIN_STEP_MS)) togetherWith
                        fadeOut(tween(Motion.LOGIN_STEP_MS))
                },
                // Keyed by the step, not by the value: a poll flipping `polling` must not
                // cross-fade the panel, and a countdown tick must not either.
                contentKey = { it::class },
                label = "login step",
            ) { step ->
                when (step) {
                    is LoginUiState.Checking -> Busy("Checking your sign-in…")
                    is LoginUiState.Waiting -> Busy("Asking TIDAL for a code…")
                    is LoginUiState.Verifying -> Busy("Finishing the sign-in…")
                    is LoginUiState.LoggedOut -> SignInChoices(actions)
                    is LoginUiState.DeviceCode -> DeviceCodePanel(step, actions, clock)
                    is LoginUiState.PkceAwaitingPaste -> PkcePastePanel(step, actions)
                    is LoginUiState.Failed -> Problem(
                        title = "Sign-in failed",
                        body = step.message,
                        actionLabel = "Try again",
                        onAction = { actions.onRetry(step.retry) },
                        actions = actions,
                    )

                    is LoginUiState.Expired -> Problem(
                        title = "That code expired",
                        body = "Codes are only valid for a few minutes. Ask for a new one and " +
                            "it will work the same way.",
                        actionLabel = "Get a new code",
                        onAction = actions.onStartDeviceLogin,
                        actions = actions,
                    )

                    // The shell routes away on this one; drawn as busy so a frame between
                    // the sign-in and the shell is not an empty screen.
                    is LoginUiState.LoggedIn -> Busy("Signed in. Opening Dunlin…")
                }
            }

            HorizontalDivider()
            Footer()
        }
    }
}

/**
 * The core did not start. The message is the core's own, because a phone is the only place
 * this can happen and that text is the whole of what can be sent back from one.
 *
 * "Use demo data" only exists in a debug build: it writes the Kotlin fake into the settings
 * and takes effect on the next app start, because the backend is built once per process and
 * swapping it under a live media session would leave the car pointing at a dead transport.
 */
@Composable
private fun CoreProblem(message: String, onUseDemoData: (() -> Unit)?) {
    Column(
        verticalArrangement = Arrangement.spacedBy(Dimens.gapTiny),
        modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite },
    ) {
        Text(
            text = "Dunlin's player did not start",
            style = MaterialTheme.typography.titleMedium,
            color = MaterialTheme.colorScheme.error,
        )
        Text(text = message, style = MaterialTheme.typography.bodyMedium)
        Text(
            text = "Settings > Diagnostics has the full report; sending it is what makes " +
                "this fixable.",
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        if (onUseDemoData != null) {
            OutlinedButton(
                onClick = onUseDemoData,
                modifier = Modifier.defaultMinSize(minHeight = Dimens.touchTarget),
            ) {
                Text("Use demo data")
            }
        }
    }
}

@Composable
private fun Header() {
    Column(verticalArrangement = Arrangement.spacedBy(Dimens.gapTiny)) {
        Text("Dunlin", style = MaterialTheme.typography.headlineMedium)
        Text(
            text = "Sign in with your TIDAL account to listen.",
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
}

@Composable
private fun SignInChoices(actions: LoginActions) {
    Column(verticalArrangement = Arrangement.spacedBy(Dimens.gap)) {
        Button(
            onClick = actions.onStartDeviceLogin,
            modifier = Modifier.fillMaxWidth().defaultMinSize(minHeight = Dimens.touchTarget),
        ) {
            Text("Sign in with TIDAL")
        }
        Text(
            text = "Shows a short code to enter on any device with a browser.",
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        OutlinedButton(
            onClick = actions.onStartPkceLogin,
            modifier = Modifier.fillMaxWidth().defaultMinSize(minHeight = Dimens.touchTarget),
        ) {
            Text("Hi-res sign-in (paste a link)")
        }
        Text(
            text = "The longer way round, and the one that unlocks the highest quality: sign " +
                "in in a browser, then paste the link it ends on back here.",
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
}

/** Every "something is happening" state, so none of them is a blank screen. */
@Composable
private fun Busy(text: String) {
    Column(
        modifier = Modifier.fillMaxWidth().semantics { liveRegion = LiveRegionMode.Polite },
        verticalArrangement = Arrangement.spacedBy(Dimens.gap),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        CircularProgressIndicator()
        Text(text, style = MaterialTheme.typography.bodyMedium)
    }
}

/**
 * A failure or an expiry. Both get the same shape — what went wrong in the backend's own
 * words, one obvious way forward, and the other flow still reachable — because a user
 * locked out of the app needs an exit, not an explanation of whose fault it was.
 */
@Composable
private fun Problem(
    title: String,
    body: String,
    actionLabel: String,
    onAction: () -> Unit,
    actions: LoginActions,
) {
    Column(
        modifier = Modifier.fillMaxWidth().semantics { liveRegion = LiveRegionMode.Polite },
        verticalArrangement = Arrangement.spacedBy(Dimens.gap),
    ) {
        Text(title, style = MaterialTheme.typography.titleMedium, color = MaterialTheme.colorScheme.error)
        Text(body, style = MaterialTheme.typography.bodyMedium)
        Button(
            onClick = onAction,
            modifier = Modifier.fillMaxWidth().defaultMinSize(minHeight = Dimens.touchTarget),
        ) {
            Text(actionLabel)
        }
        OutlinedButton(
            onClick = actions.onCancel,
            modifier = Modifier.fillMaxWidth().defaultMinSize(minHeight = Dimens.touchTarget),
        ) {
            Text("Back to the sign-in choices")
        }
    }
}

@Composable
private fun Footer() {
    Text(
        text = "Dunlin is an unofficial third-party client and is not affiliated with TIDAL. " +
            "Your password is never typed into this app: the sign-in happens on TIDAL's own " +
            "pages in your browser.",
        style = MaterialTheme.typography.bodySmall,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
    )
}
