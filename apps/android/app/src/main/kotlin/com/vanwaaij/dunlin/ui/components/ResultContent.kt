package com.vanwaaij.dunlin.ui.components

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextAlign
import com.vanwaaij.dunlin.backend.BackendResult
import com.vanwaaij.dunlin.ui.theme.Dimens

/**
 * The loading / error / empty wrapper every screen uses, so no screen can ever be blank.
 *
 * The error text is whatever the backend put in [BackendResult.Failed]: the backend owns
 * the wording, the UI only adds a retry button.
 */
@Composable
fun <T> ResultContent(
    result: BackendResult<T>,
    onRetry: () -> Unit,
    modifier: Modifier = Modifier,
    isEmpty: (T) -> Boolean = { false },
    emptyTitle: String = "Nothing here yet",
    emptyBody: String? = null,
    content: @Composable (T) -> Unit,
) {
    when (result) {
        BackendResult.Loading -> CenteredMessage(modifier) { CircularProgressIndicator() }
        is BackendResult.Failed -> CenteredMessage(modifier) {
            Message(title = "Could not load this", body = result.message)
            Box(Modifier.height(Dimens.gap))
            Button(onClick = onRetry) { Text("Try again") }
        }

        is BackendResult.Ok -> if (isEmpty(result.value)) {
            CenteredMessage(modifier) { Message(title = emptyTitle, body = emptyBody) }
        } else {
            content(result.value)
        }
    }
}

@Composable
private fun CenteredMessage(modifier: Modifier, content: @Composable () -> Unit) {
    Column(
        modifier = modifier.fillMaxSize().padding(Dimens.gapLarge),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        content()
    }
}

@Composable
private fun Message(title: String, body: String?) {
    Text(
        text = title,
        style = MaterialTheme.typography.titleMedium,
        textAlign = TextAlign.Center,
    )
    if (body != null) {
        Text(
            text = body,
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            textAlign = TextAlign.Center,
            modifier = Modifier.padding(top = Dimens.gapSmall),
        )
    }
}
