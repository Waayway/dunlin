package com.vanwaaij.dunlin.ui.screens

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Modifier
import com.vanwaaij.dunlin.backend.BackendResult
import com.vanwaaij.dunlin.domain.Lyrics
import com.vanwaaij.dunlin.ui.components.ResultContent
import com.vanwaaij.dunlin.ui.theme.Dimens

/**
 * The lyrics pane of Now Playing. Synced lyrics highlight the active line and scroll it
 * into view; unsynced lyrics are a plain list. A track with no lyrics shows the backend's
 * message, not an empty box.
 */
@Composable
fun LyricsPane(
    lyrics: BackendResult<Lyrics>,
    positionMs: Long,
    onRetry: () -> Unit,
    modifier: Modifier = Modifier,
) {
    ResultContent(
        result = lyrics,
        onRetry = onRetry,
        modifier = modifier,
        isEmpty = { it.lines.isEmpty() },
        emptyTitle = "No lyrics for this track",
    ) { value ->
        val active = value.activeLineAt(positionMs)
        val listState = rememberLazyListState()
        LaunchedEffect(active) {
            if (active != null) listState.animateScrollToItem(active)
        }
        LazyColumn(
            state = listState,
            contentPadding = PaddingValues(vertical = Dimens.gapLarge),
        ) {
            itemsIndexed(value.lines) { index, line ->
                Text(
                    text = line.text,
                    style = MaterialTheme.typography.titleMedium,
                    color = if (index == active) {
                        MaterialTheme.colorScheme.primary
                    } else {
                        MaterialTheme.colorScheme.onSurfaceVariant
                    },
                    modifier = Modifier.padding(horizontal = Dimens.gutter, vertical = Dimens.gapTiny),
                )
            }
        }
    }
}
