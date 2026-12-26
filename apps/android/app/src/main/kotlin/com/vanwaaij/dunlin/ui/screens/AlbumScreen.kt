package com.vanwaaij.dunlin.ui.screens

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import com.vanwaaij.dunlin.backend.BackendResult
import com.vanwaaij.dunlin.domain.AlbumDetail
import com.vanwaaij.dunlin.domain.DurationFormat
import com.vanwaaij.dunlin.domain.SortOrder
import com.vanwaaij.dunlin.domain.Track
import com.vanwaaij.dunlin.domain.TrackId
import com.vanwaaij.dunlin.domain.trackCountLabel
import com.vanwaaij.dunlin.ui.components.DetailHeader
import com.vanwaaij.dunlin.ui.components.ResultContent
import com.vanwaaij.dunlin.ui.components.TrackList

/** Callbacks for a detail page with a track list. Shared by album, playlist and artist. */
data class TrackListEvents(
    val onPlayAll: () -> Unit,
    val onShuffleAll: () -> Unit,
    val onPlayTrack: (Track) -> Unit,
    val onBlockedTrack: (Track) -> Unit,
    val onOpenSort: () -> Unit,
    val onRetry: () -> Unit,
    /** D-21: opens the track-overflow sheet. A no-op default so a page with no use for
     * it (none, today) does not have to say so. */
    val onOpenMenu: (Track) -> Unit = {},
)

/** The album page: header with play/shuffle/sort, then the virtualised track list. */
@Composable
fun AlbumScreen(
    state: BackendResult<AlbumDetail>,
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
        emptyTitle = "This album has no tracks",
    ) { detail ->
        // Remembered: summing sixty durations and building the string ran on every
        // recomposition of the screen, header included.
        val subtitle = remember(detail, sort) {
            "${detail.album.artistName} · ${detail.album.year} · " +
                "${trackCountLabel(detail.album.trackCount)} · " +
                DurationFormat.coarse(detail.tracks.sumOf { it.durationMs }) +
                " · sorted by ${sort.key.label}"
        }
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
                    coverUrl = detail.album.coverUrl,
                    coverId = detail.album.id.value,
                    title = detail.album.title,
                    subtitle = subtitle,
                    onPlay = events.onPlayAll,
                    onShuffle = events.onShuffleAll,
                    onSort = events.onOpenSort,
                )
            },
        )
    }
}
