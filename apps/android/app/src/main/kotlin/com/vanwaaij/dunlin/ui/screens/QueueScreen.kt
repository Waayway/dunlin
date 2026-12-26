package com.vanwaaij.dunlin.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Close
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextAlign
import com.vanwaaij.dunlin.ui.components.PressableIconButton
import com.vanwaaij.dunlin.ui.player.QueueState
import com.vanwaaij.dunlin.domain.QueueItem
import com.vanwaaij.dunlin.domain.QueueOrigin
import com.vanwaaij.dunlin.ui.components.TrackRow
import com.vanwaaij.dunlin.ui.theme.Dimens

/**
 * The queue, in the desktop's three sections: what is playing now, what the user queued
 * next, and the rest of the context (album, playlist or radio) that follows it.
 *
 * Takes [QueueState], not the whole player snapshot: the queue has nothing to say about the
 * playback position, and a 60-row list must not re-measure itself twice a second.
 */
@Composable
fun QueueScreen(
    queue: QueueState,
    onPlayNow: (QueueItem) -> Unit,
    onRemove: (QueueItem) -> Unit,
    onClearUserQueue: () -> Unit,
    modifier: Modifier = Modifier,
    contentPadding: PaddingValues = PaddingValues(),
) {
    val current = queue.current
    if (queue.isEmpty) {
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
                )
            }
        }
        if (queue.userQueue.isNotEmpty()) {
            header("Next in queue", onClear = onClearUserQueue)
            queueItems(queue.userQueue, onPlayNow, onRemove)
        }
        if (queue.contextQueue.isNotEmpty()) {
            header(
                if (queue.contextLabel.isBlank()) "Next up" else "Next from ${queue.contextLabel}",
            )
            // The sub-heading goes right before the first entry the queue ran out and
            // kept going with on its own (phase 25/D18 autoplay) — the same split the
            // desktop's queue page draws (F-17).
            val recommendedAt = queue.contextQueue.indexOfFirst { it.origin == QueueOrigin.Autoplay }
            if (recommendedAt < 0) {
                queueItems(queue.contextQueue, onPlayNow, onRemove)
            } else {
                if (recommendedAt > 0) {
                    queueItems(queue.contextQueue.subList(0, recommendedAt), onPlayNow, onRemove)
                }
                header("Recommended")
                queueItems(
                    queue.contextQueue.subList(recommendedAt, queue.contextQueue.size),
                    onPlayNow,
                    onRemove,
                )
            }
        }
    }
}

/** [onClear], when given, puts a "Clear" button at the end of the row (the user queue's
 * own header, as the desktop's "Next in queue" does). */
private fun LazyListScope.header(title: String, onClear: (() -> Unit)? = null) {
    item(key = "header-$title") {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = Dimens.gutter, vertical = Dimens.gapSmall),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Text(text = title, style = MaterialTheme.typography.titleLarge)
            if (onClear != null) {
                TextButton(onClick = onClear) { Text("Clear") }
            }
        }
    }
}

private fun LazyListScope.queueItems(
    items: List<QueueItem>,
    onPlayNow: (QueueItem) -> Unit,
    onRemove: (QueueItem) -> Unit,
) {
    // contentType: every row here is the same shape, so the lazy layout reuses the node
    // instead of rebuilding one when the queue scrolls.
    items(items = items, key = { it.entryId }, contentType = { "queue-item" }) { entry ->
        TrackRow(
            track = entry.track,
            onClick = { onPlayNow(entry) },
            // The queue is the one list in the app that is edited while it is on screen —
            // removed, re-ordered, added to — so this is where `animateItem` earns its
            // keep: a removed row closes the gap instead of the rows below it jumping up.
            modifier = Modifier.animateItem(),
            trailing = {
                PressableIconButton(onClick = { onRemove(entry) }) {
                    Icon(Icons.Filled.Close, contentDescription = "Remove from queue")
                }
            },
        )
    }
}
