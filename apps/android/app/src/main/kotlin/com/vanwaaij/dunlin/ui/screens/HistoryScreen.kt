package com.vanwaaij.dunlin.ui.screens

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import com.vanwaaij.dunlin.backend.BackendResult
import com.vanwaaij.dunlin.domain.HistoryEntry
import com.vanwaaij.dunlin.domain.SortOrder
import com.vanwaaij.dunlin.domain.Track
import com.vanwaaij.dunlin.domain.TrackId
import com.vanwaaij.dunlin.ui.components.ResultContent
import com.vanwaaij.dunlin.ui.components.TrackList
import com.vanwaaij.dunlin.ui.theme.Dimens

/** Listening history, with the same sort sheet as the other track lists. */
@Composable
fun HistoryScreen(
    state: BackendResult<List<HistoryEntry>>,
    tracks: List<Track>,
    sort: SortOrder,
    allowAi: Boolean,
    currentTrackId: TrackId?,
    events: TrackListEvents,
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
    ) {
        TrackList(
            tracks = tracks,
            currentTrackId = currentTrackId,
            allowAi = allowAi,
            onPlay = events.onPlayTrack,
            onBlocked = events.onBlockedTrack,
            onToggleFavorite = events.onToggleFavorite,
            contentPadding = contentPadding,
            header = {
                TextButton(
                    onClick = events.onOpenSort,
                    modifier = Modifier.padding(horizontal = Dimens.gapSmall),
                ) {
                    Text("Sorted by ${sort.key.label}")
                }
            },
        )
    }
}
