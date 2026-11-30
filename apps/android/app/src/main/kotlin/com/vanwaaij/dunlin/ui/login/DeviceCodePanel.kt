package com.vanwaaij.dunlin.ui.login

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import com.vanwaaij.dunlin.ui.theme.Dimens
import kotlinx.coroutines.delay

/**
 * The primary sign-in: a code to type on another device, the page to type it on, and a
 * countdown. There is no "I did it" button on purpose — the state machine polls by itself,
 * so the screen changes the moment TIDAL says yes and a button would only be a way to get
 * the timing wrong.
 */
@Composable
fun DeviceCodePanel(
    state: LoginUiState.DeviceCode,
    actions: LoginActions,
    clock: () -> Long,
    modifier: Modifier = Modifier,
) {
    Column(modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(Dimens.gap)) {
        Text(
            text = "Open this page on any device and enter the code:",
            style = MaterialTheme.typography.bodyMedium,
        )

        Card(Modifier.fillMaxWidth()) {
            Column(
                Modifier.fillMaxWidth().padding(Dimens.gutter),
                verticalArrangement = Arrangement.spacedBy(Dimens.gap),
            ) {
                CodeText(state.userCode)
                Row(horizontalArrangement = Arrangement.spacedBy(Dimens.gapSmall)) {
                    OutlinedButton(
                        onClick = { actions.onCopy("Sign-in code", state.userCode) },
                        modifier = Modifier.defaultMinSize(minHeight = Dimens.touchTarget),
                    ) {
                        Text("Copy code")
                    }
                }
            }
        }

        VerificationUrlButton(url = state.verificationUrl, actions = actions)

        Countdown(expiresAtMs = state.expiresAtMs, clock = clock)

        if (state.polling) {
            // Only while a poll is actually out, so it is honest about what is happening.
            LinearProgressIndicator(Modifier.fillMaxWidth())
        }
        Text(
            text = "Dunlin is checking by itself — you do not have to come back here.",
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )

        TextButton(
            onClick = actions.onCancel,
            modifier = Modifier.defaultMinSize(minHeight = Dimens.touchTarget),
        ) {
            Text("Cancel")
        }
    }
}

/**
 * The code itself. `clearAndSetSemantics` replaces what TalkBack would otherwise read —
 * "DUNL1N" as a word — with the spelled-out form, because this is a string the user has to
 * copy character by character onto another device.
 */
@Composable
private fun CodeText(userCode: String) {
    Text(
        text = userCode,
        style = MaterialTheme.typography.displaySmall,
        textAlign = TextAlign.Center,
        modifier = Modifier
            .fillMaxWidth()
            .clearAndSetSemantics {
                contentDescription = "Sign-in code: ${LoginCountdown.spelled(userCode)}"
            },
    )
}

/**
 * The page to open. A button and not a link, because tapping underlined text is the thing
 * that is hardest to hit; the URL is shown underneath so it can be read out or typed by
 * hand, and copied when no browser took the intent.
 */
@Composable
private fun VerificationUrlButton(url: String, actions: LoginActions) {
    var failed by remember(url) { mutableStateOf(false) }
    Column(verticalArrangement = Arrangement.spacedBy(Dimens.gapSmall)) {
        Button(
            onClick = { failed = !actions.onOpenUrl(url) },
            modifier = Modifier.fillMaxWidth().defaultMinSize(minHeight = Dimens.touchTarget),
        ) {
            Text("Open the sign-in page")
        }
        Text(
            text = url,
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        if (failed) {
            Text(
                text = "No browser on this phone took that address. Copy it and open it elsewhere.",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.error,
                modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite },
            )
        }
        OutlinedButton(
            onClick = { actions.onCopy("Sign-in page", url) },
            modifier = Modifier.defaultMinSize(minHeight = Dimens.touchTarget),
        ) {
            Text("Copy address")
        }
    }
}

/**
 * "Expires in 4:32". The tick is local to this composable: the state machine's deadline is
 * what is authoritative, and a per-second state emission would recompose the whole screen
 * once a second for one line of text.
 */
@Composable
private fun Countdown(expiresAtMs: Long, clock: () -> Long) {
    val remaining by produceState(initialValue = expiresAtMs - clock(), expiresAtMs) {
        while (value > 0) {
            delay(LoginCountdown.TICK_MS)
            value = expiresAtMs - clock()
        }
    }
    Text(
        text = "Expires in ${LoginCountdown.clock(remaining)}",
        style = MaterialTheme.typography.bodyMedium,
        modifier = Modifier.clearAndSetSemantics {
            contentDescription = LoginCountdown.spoken(remaining)
        },
    )
}
