package com.vanwaaij.dunlin.ui.screens

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import com.vanwaaij.dunlin.backend.BackendResult
import com.vanwaaij.dunlin.domain.AiFilter
import com.vanwaaij.dunlin.domain.HistoryEntry
import com.vanwaaij.dunlin.domain.SortOrder
import com.vanwaaij.dunlin.domain.TrackId
import com.vanwaaij.dunlin.ui.components.ResultContent
import com.vanwaaij.dunlin.ui.components.TrackRow
import com.vanwaaij.dunlin.ui.theme.Dimens

/**
 * One history row's key: position plus the play's own timestamp and track id (D-7). The
 * same track can appear twice -- that is the whole point of a history list -- so the
 * track id alone is not enough and gave Compose two equal keys.
 */
internal fun historyRowKey(index: Int, entry: HistoryEntry): String =
    "$index-${entry.playedAtEpochSecond}-${entry.track.id.value}"

/** Listening history, with the same sort sheet as the other track lists. */
@Composable
fun HistoryScreen(
    state: BackendResult<List<HistoryEntry>>,
    entries: List<HistoryEntry>,
    sort: SortOrder,
    allowAi: Boolean,
    currentTrackId: TrackId?,
    playedAgo: (HistoryEntry) -> String,
    events: TrackListEvents,
    isRefreshing: Boolean,
    onRefresh: () -> Unit,
    modifier: Modifier = Modifier,
    contentPadding: PaddingValues = PaddingValues(),
) {
    ResultContent(
        result = state,
        onRetry = events.onRetry,
        modifier = modifier,
        isEmpty = { it.isEmpty() },
        emptyTitle = "No history yet",
        emptyBody = "Tracks you play show up here.",
        isRefreshing = isRefreshing,
        onRefresh = onRefresh,
    ) {
        LazyColumn(modifier = Modifier.fillMaxSize(), contentPadding = contentPadding) {
            item(key = "header") {
                TextButton(
                    onClick = events.onOpenSort,
                    modifier = Modifier.padding(horizontal = Dimens.gapSmall),
                ) {
                    Text("Sorted by ${sort.key.label}")
                }
            }
            itemsIndexed(
                items = entries,
                key = { index, entry -> historyRowKey(index, entry) },
                contentType = { _, _ -> "track" },
            ) { _, entry ->
                val track = entry.track
                val blocked = AiFilter.isBlocked(track, allowAi)
                TrackRow(
                    track = track,
                    isCurrent = track.id == currentTrackId,
                    blocked = blocked,
                    onClick = { if (blocked) events.onBlockedTrack(track) else events.onPlayTrack(track) },
                    onOpenMenu = { events.onOpenMenu(track) },
                    trailing = {
                        Text(
                            text = playedAgo(entry),
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    },
                )
            }
        }
    }
}
