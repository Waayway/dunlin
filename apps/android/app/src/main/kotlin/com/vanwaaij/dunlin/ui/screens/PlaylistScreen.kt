package com.vanwaaij.dunlin.ui.screens

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import com.vanwaaij.dunlin.backend.BackendResult
import com.vanwaaij.dunlin.domain.DurationFormat
import com.vanwaaij.dunlin.domain.PlaylistDetail
import com.vanwaaij.dunlin.domain.SortOrder
import com.vanwaaij.dunlin.domain.Track
import com.vanwaaij.dunlin.domain.TrackId
import com.vanwaaij.dunlin.domain.trackCountLabel
import com.vanwaaij.dunlin.images.PlaylistMosaics
import com.vanwaaij.dunlin.ui.components.DetailHeader
import com.vanwaaij.dunlin.ui.components.PlaylistMosaic
import com.vanwaaij.dunlin.ui.components.ResultContent
import com.vanwaaij.dunlin.ui.components.TrackList

/**
 * The playlist page. The track list is a [TrackList] (a `LazyColumn`), so a long playlist
 * is virtualised by default and the trailing columns stay aligned in every row.
 */
@Composable
fun PlaylistScreen(
    state: BackendResult<PlaylistDetail>,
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
        isEmpty = { it.tracks.isEmpty() },
        emptyTitle = "This playlist is empty",
    ) { detail ->
        TrackList(
            tracks = tracks,
            currentTrackId = currentTrackId,
            allowAi = allowAi,
            onPlay = events.onPlayTrack,
            onBlocked = events.onBlockedTrack,
            onOpenMenu = events.onOpenMenu,
            contentPadding = contentPadding,
            header = {
                DetailHeader(
                    coverUrl = detail.playlist.coverUrl,
                    coverId = detail.playlist.id.value,
                    title = detail.playlist.title,
                    // The duration is summed from the tracks on this page: the core's
                    // `Playlist` has no total, and this is the one place that has the
                    // tracks to add up.
                    subtitle = listOfNotNull(
                        detail.playlist.creatorName,
                        trackCountLabel(detail.playlist.trackCount),
                        DurationFormat.coarse(detail.tracks.sumOf { it.durationMs }),
                        "sorted by ${sort.key.label}",
                    ).joinToString(" · "),
                    onPlay = events.onPlayAll,
                    onShuffle = events.onShuffleAll,
                    onSort = events.onOpenSort,
                    cover = { coverModifier ->
                        // The one screen that has the tracks, so the one that can build
                        // TIDAL's 2x2 mosaic for a playlist with no cover of its own.
                        PlaylistMosaic(
                            playlist = detail.playlist,
                            trackCovers = PlaylistMosaics.distinctCovers(detail.tracks),
                            modifier = coverModifier,
                            shape = MaterialTheme.shapes.medium,
                        )
                    },
                )
            },
        )
    }
}
