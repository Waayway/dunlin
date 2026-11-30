package com.vanwaaij.dunlin.ui.components

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import com.vanwaaij.dunlin.domain.AiFilter
import com.vanwaaij.dunlin.domain.Track
import com.vanwaaij.dunlin.domain.TrackId

/**
 * The virtualised track list used by every list screen. A [LazyColumn] by default, so a
 * 60-track playlist only composes the rows on screen, and the fixed trailing columns of
 * [TrackRow] keep hearts, quality pills and durations aligned down the list.
 *
 * [allowAi] decides whether an AI-tagged row is playable; the row is dimmed and the tap
 * reports [AiFilter.BLOCKED_MESSAGE] instead (decision D4). The caller has already removed
 * whatever the filter hides, so this never silently drops a row.
 */
@Composable
fun TrackList(
    tracks: List<Track>,
    currentTrackId: TrackId?,
    allowAi: Boolean,
    onPlay: (Track) -> Unit,
    onBlocked: (Track) -> Unit,
    onToggleFavorite: (Track) -> Unit,
    modifier: Modifier = Modifier,
    contentPadding: PaddingValues = PaddingValues(),
    header: (@Composable () -> Unit)? = null,
) {
    LazyColumn(modifier = modifier.fillMaxSize(), contentPadding = contentPadding) {
        if (header != null) {
            item(key = "header") { header() }
        }
        items(items = tracks, key = { it.id.value }, contentType = { "track" }) { track ->
            val blocked = AiFilter.isBlocked(track, allowAi)
            TrackRow(
                track = track,
                isCurrent = track.id == currentTrackId,
                blocked = blocked,
                onClick = { if (blocked) onBlocked(track) else onPlay(track) },
                onToggleFavorite = { onToggleFavorite(track) },
            )
        }
    }
}
