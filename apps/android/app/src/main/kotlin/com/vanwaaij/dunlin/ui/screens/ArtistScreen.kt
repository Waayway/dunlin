package com.vanwaaij.dunlin.ui.screens

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import com.vanwaaij.dunlin.backend.BackendResult
import com.vanwaaij.dunlin.domain.AiFilter
import com.vanwaaij.dunlin.domain.ArtistDetail
import com.vanwaaij.dunlin.domain.Track
import com.vanwaaij.dunlin.domain.TrackId
import com.vanwaaij.dunlin.domain.trackListKey
import com.vanwaaij.dunlin.ui.components.AlbumCard
import com.vanwaaij.dunlin.ui.components.DetailHeader
import com.vanwaaij.dunlin.ui.components.ResultContent
import com.vanwaaij.dunlin.ui.components.TrackRow
import com.vanwaaij.dunlin.ui.theme.Dimens

/** The artist page: header, top tracks, then the albums as a shelf. */
@Composable
fun ArtistScreen(
    state: BackendResult<ArtistDetail>,
    allowAi: Boolean,
    currentTrackId: TrackId?,
    events: TrackListEvents,
    onAlbumClick: (String) -> Unit,
    modifier: Modifier = Modifier,
    contentPadding: PaddingValues = PaddingValues(),
) {
    ResultContent(
        result = state,
        onRetry = events.onRetry,
        modifier = modifier,
        isEmpty = { it.topTracks.isEmpty() && it.albums.isEmpty() },
        emptyTitle = "Nothing for this artist",
    ) { detail ->
        LazyColumn(contentPadding = contentPadding) {
            item(key = "header") {
                DetailHeader(
                    coverUrl = detail.artist.pictureUrl,
                    coverId = detail.artist.id.value,
                    title = detail.artist.name,
                    subtitle = "${detail.albums.size} albums · ${detail.topTracks.size} top tracks",
                    onPlay = events.onPlayAll,
                    onShuffle = events.onShuffleAll,
                )
            }
            if (detail.topTracks.isNotEmpty()) {
                item(key = "top-tracks-title") { SectionTitle("Top tracks") }
                itemsIndexed(
                    items = detail.topTracks,
                    key = ::trackListKey,
                    contentType = { _, _ -> "track" },
                ) { _, track: Track ->
                    val blocked = AiFilter.isBlocked(track, allowAi)
                    TrackRow(
                        track = track,
                        isCurrent = track.id == currentTrackId,
                        blocked = blocked,
                        onClick = { if (blocked) events.onBlockedTrack(track) else events.onPlayTrack(track) },
                        onOpenMenu = { events.onOpenMenu(track) },
                    )
                }
            }
            if (detail.albums.isNotEmpty()) {
                item(key = "albums-title") { SectionTitle("Albums") }
                item(key = "albums") {
                    LazyRow(contentPadding = PaddingValues(horizontal = Dimens.gap)) {
                        items(items = detail.albums, key = { it.id.value }, contentType = { "album" }) { album ->
                            AlbumCard(album = album, onClick = { onAlbumClick(album.id.value) })
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun SectionTitle(text: String) {
    Text(
        text = text,
        style = MaterialTheme.typography.titleLarge,
        modifier = Modifier.padding(horizontal = Dimens.gutter, vertical = Dimens.gapSmall),
    )
}
