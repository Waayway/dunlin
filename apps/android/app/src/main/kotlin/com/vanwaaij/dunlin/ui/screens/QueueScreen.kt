package com.vanwaaij.dunlin.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Close
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextAlign
import com.vanwaaij.dunlin.domain.PlayerState
import com.vanwaaij.dunlin.domain.QueueItem
import com.vanwaaij.dunlin.ui.components.TrackRow
import com.vanwaaij.dunlin.ui.theme.Dimens

/**
 * The queue, in the desktop's three sections: what is playing now, what the user queued
 * next, and the rest of the context (album, playlist or radio) that follows it.
 */
@Composable
fun QueueScreen(
    state: PlayerState,
    onPlayNow: (QueueItem) -> Unit,
    onRemove: (QueueItem) -> Unit,
    onToggleFavorite: (QueueItem) -> Unit,
    modifier: Modifier = Modifier,
    contentPadding: PaddingValues = PaddingValues(),
) {
    val current = state.current
    if (current == null && state.userQueue.isEmpty() && state.contextQueue.isEmpty()) {
        Column(
            modifier = modifier.fillMaxSize().padding(Dimens.gapLarge),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.Center,
        ) {
            Text("The queue is empty", style = MaterialTheme.typography.titleMedium)
            Text(
                text = "Play an album or a playlist and it fills up here.",
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                textAlign = TextAlign.Center,
                modifier = Modifier.padding(top = Dimens.gapSmall),
            )
        }
        return
    }

    LazyColumn(modifier = modifier, contentPadding = contentPadding) {
        if (current != null) {
            header("Now playing")
            item(key = "current") {
                TrackRow(
                    track = current,
                    isCurrent = true,
                    onClick = {},
                    onToggleFavorite = {},
                )
            }
        }
        if (state.userQueue.isNotEmpty()) {
            header("Next in queue")
            queueItems(state.userQueue, onPlayNow, onRemove, onToggleFavorite)
        }
        if (state.contextQueue.isNotEmpty()) {
            header(
                if (state.contextLabel.isBlank()) "Next up" else "Next from ${state.contextLabel}",
            )
            queueItems(state.contextQueue, onPlayNow, onRemove, onToggleFavorite)
        }
    }
}

private fun LazyListScope.header(title: String) {
    item(key = "header-$title") {
        Text(
            text = title,
            style = MaterialTheme.typography.titleLarge,
            modifier = Modifier.padding(horizontal = Dimens.gutter, vertical = Dimens.gapSmall),
        )
    }
}

private fun LazyListScope.queueItems(
    items: List<QueueItem>,
    onPlayNow: (QueueItem) -> Unit,
    onRemove: (QueueItem) -> Unit,
    onToggleFavorite: (QueueItem) -> Unit,
) {
    items(items = items, key = { it.entryId }) { entry ->
        TrackRow(
            track = entry.track,
            onClick = { onPlayNow(entry) },
            onToggleFavorite = { onToggleFavorite(entry) },
            trailing = {
                IconButton(onClick = { onRemove(entry) }) {
                    Icon(Icons.Filled.Close, contentDescription = "Remove from queue")
                }
            },
        )
    }
}
