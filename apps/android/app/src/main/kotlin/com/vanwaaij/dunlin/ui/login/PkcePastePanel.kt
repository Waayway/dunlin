package com.vanwaaij.dunlin.ui.login

import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.input.ImeAction
import com.vanwaaij.dunlin.ui.theme.Dimens

/**
 * The secondary, hi-res sign-in, the same shape as the desktop's: open the sign-in page,
 * sign in there, then paste the address the browser ended up on.
 *
 * The paste is checked locally before anything is sent ([RedirectLink]), so a wrong paste
 * costs a sentence rather than a round trip and a generic backend error. The text survives
 * a rotation (`rememberSaveable`): having to paste twice because the phone turned would be
 * the most annoying possible bug in this screen.
 */
@Composable
fun PkcePastePanel(
    state: LoginUiState.PkceAwaitingPaste,
    actions: LoginActions,
    modifier: Modifier = Modifier,
) {
    var pasted by rememberSaveable(state.url) { mutableStateOf("") }
    var problem by remember(state.url) { mutableStateOf<String?>(null) }

    // Opened once per URL, not on every recomposition: a browser that reopened itself every
    // time this screen redrew would be unusable.
    LaunchedEffect(state.url) { actions.onOpenUrl(state.url) }

    Column(modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(Dimens.gap)) {
        Text("Hi-res sign-in", style = MaterialTheme.typography.titleMedium)
        Text(
            text = "Sign in on the page that opened, then come back and paste the address " +
                "the browser finished on. It is a long link containing \"code=\".",
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )

        OutlinedButton(
            onClick = { actions.onOpenUrl(state.url) },
            modifier = Modifier.fillMaxWidth().defaultMinSize(minHeight = Dimens.touchTarget),
        ) {
            Text("Open the sign-in page again")
        }

        OutlinedTextField(
            value = pasted,
            onValueChange = {
                pasted = it
                problem = null
            },
            modifier = Modifier.fillMaxWidth(),
            label = { Text("The address the browser ended on") },
            isError = problem != null,
            singleLine = false,
            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
            supportingText = {
                Text(problem ?: "Nothing is sent until you tap Continue.")
            },
        )

        Row(horizontalArrangement = Arrangement.spacedBy(Dimens.gapSmall)) {
            OutlinedButton(
                onClick = {
                    val clip = actions.onPasteFromClipboard()
                    if (clip == null) {
                        problem = NOTHING_ON_CLIPBOARD
                    } else {
                        pasted = clip
                        problem = RedirectLink.problem(clip)
                    }
                },
                modifier = Modifier.defaultMinSize(minHeight = Dimens.touchTarget),
            ) {
                Text("Paste")
            }
            Button(
                onClick = {
                    val found = RedirectLink.problem(pasted)
                    problem = found
                    if (found == null) actions.onSubmitRedirectLink(pasted)
                },
                modifier = Modifier.defaultMinSize(minHeight = Dimens.touchTarget),
            ) {
                Text("Continue")
            }
        }

        TextButton(
            onClick = actions.onCancel,
            modifier = Modifier.defaultMinSize(minHeight = Dimens.touchTarget),
        ) {
            Text("Cancel")
        }
    }
}

private const val NOTHING_ON_CLIPBOARD = "There is no text on the clipboard to paste."
