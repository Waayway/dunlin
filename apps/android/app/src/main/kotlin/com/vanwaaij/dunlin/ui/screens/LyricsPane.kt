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
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import com.vanwaaij.dunlin.backend.BackendResult
import com.vanwaaij.dunlin.domain.Lyrics
import com.vanwaaij.dunlin.ui.components.LoadingShape
import com.vanwaaij.dunlin.ui.components.ResultContent
import com.vanwaaij.dunlin.ui.theme.Dimens

/**
 * The lyrics pane of Now Playing. Synced lyrics highlight the active line and scroll it
 * into view; unsynced lyrics are a plain list. A track with no lyrics shows the backend's
 * message, not an empty box.
 *
 * [positionMs] is a lambda read inside a `derivedStateOf`: the active line only changes
 * every few seconds, so the pane recomposes when the *line* changes rather than on every
 * position tick.
 */
@Composable
fun LyricsPane(
    lyrics: BackendResult<Lyrics>,
    positionMs: () -> Long,
    onRetry: () -> Unit,
    modifier: Modifier = Modifier,
) {
    ResultContent(
        result = lyrics,
        onRetry = onRetry,
        modifier = modifier,
        isEmpty = { it.lines.isEmpty() },
        emptyTitle = "No lyrics for this track",
        loadingShape = LoadingShape.Lines,
    ) { value ->
        val active by remember(value) { derivedStateOf { value.activeLineAt(positionMs()) } }
        val listState = rememberLazyListState()
        LaunchedEffect(active) {
            val line = active ?: return@LaunchedEffect
            listState.animateScrollToItem(line)
        }
        LazyColumn(
            state = listState,
            contentPadding = PaddingValues(vertical = Dimens.gapLarge),
        ) {
            itemsIndexed(
                items = value.lines,
                key = { index, _ -> index },
                contentType = { _, _ -> "lyric" },
            ) { index, line ->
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
