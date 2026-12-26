package com.vanwaaij.dunlin.ui.screens

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import com.vanwaaij.dunlin.backend.BackendResult
import com.vanwaaij.dunlin.domain.AiFilter
import com.vanwaaij.dunlin.domain.SearchResults
import com.vanwaaij.dunlin.domain.Track
import com.vanwaaij.dunlin.domain.TrackId
import com.vanwaaij.dunlin.domain.trackListKey
import com.vanwaaij.dunlin.ui.components.AlbumCard
import com.vanwaaij.dunlin.ui.components.ArtistRow
import com.vanwaaij.dunlin.ui.components.PlaylistRow
import com.vanwaaij.dunlin.ui.components.ResultContent
import com.vanwaaij.dunlin.ui.components.TrackRow
import com.vanwaaij.dunlin.ui.theme.Dimens

/** Everything the search screen needs; the screen itself never calls the backend. */
data class SearchEvents(
    val onQueryChange: (String) -> Unit,
    val onPlayTrack: (Track) -> Unit,
    val onBlockedTrack: (Track) -> Unit,
    val onAlbumClick: (String) -> Unit,
    val onArtistClick: (String) -> Unit,
    val onPlaylistClick: (String) -> Unit,
    val onRetry: () -> Unit,
    /** D-21: opens the track-overflow sheet. */
    val onOpenMenu: (Track) -> Unit = {},
)

/**
 * Search, in fixed sections: tracks, albums, artists, playlists.
 *
 * AI-tagged tracks stay in the results even when the filter is on — with the AI badge and
 * the [AiFilter.BLOCKED_MESSAGE] note under the section — because the owner finds such
 * tracks by typing the exact title (decision D4).
 */
@Composable
fun SearchScreen(
    query: String,
    state: BackendResult<SearchResults>,
    allowAi: Boolean,
    currentTrackId: TrackId?,
    events: SearchEvents,
    modifier: Modifier = Modifier,
    contentPadding: PaddingValues = PaddingValues(),
) {
    Column(modifier) {
        OutlinedTextField(
            value = query,
            onValueChange = events.onQueryChange,
            label = { Text("Search tracks, albums, artists, playlists") },
            singleLine = true,
            modifier = Modifier.fillMaxWidth().padding(Dimens.gutter),
        )
        ResultContent(
            result = state,
            onRetry = events.onRetry,
            isEmpty = { it.isEmpty },
            emptyTitle = if (query.isBlank()) "Search Dunlin" else "No results for \"$query\"",
            emptyBody = if (query.isBlank()) {
                "An exact title always finds a track, including AI-tagged ones."
            } else {
                null
            },
        ) { results ->
            // Hoisted out of the lazy list's lambda and remembered: it walks every result,
            // and the note it decides on only changes when the results or the setting do.
            val anyBlocked = remember(results, allowAi) {
                results.tracks.any { AiFilter.isBlocked(it, allowAi) }
            }
            LazyColumn(contentPadding = contentPadding) {
                if (results.tracks.isNotEmpty()) {
                    sectionHeader("Tracks")
                    if (anyBlocked) {
                        item(key = "ai-note") {
                            Text(
                                text = AiFilter.BLOCKED_MESSAGE,
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.primary,
                                modifier = Modifier.padding(
                                    horizontal = Dimens.gutter,
                                    vertical = Dimens.gapTiny,
                                ),
                            )
                        }
                    }
                    itemsIndexed(
                        items = results.tracks,
                        key = ::trackListKey,
                        contentType = { _, _ -> "track" },
                    ) { _, track ->
                        val blocked = AiFilter.isBlocked(track, allowAi)
                        TrackRow(
                            track = track,
                            isCurrent = track.id == currentTrackId,
                            blocked = blocked,
                            onClick = {
                                if (blocked) events.onBlockedTrack(track) else events.onPlayTrack(track)
                            },
                            onOpenMenu = { events.onOpenMenu(track) },
                        )
                    }
                }
                if (results.albums.isNotEmpty()) {
                    sectionHeader("Albums")
                    items(items = results.albums, key = { "al-${it.id.value}" }, contentType = { "album" }) { album ->
                        AlbumCard(album = album, onClick = { events.onAlbumClick(album.id.value) })
                    }
                }
                if (results.artists.isNotEmpty()) {
                    sectionHeader("Artists")
                    items(items = results.artists, key = { "ar-${it.id.value}" }, contentType = { "artist" }) { artist ->
                        ArtistRow(artist = artist, onClick = { events.onArtistClick(artist.id.value) })
                    }
                }
                if (results.playlists.isNotEmpty()) {
                    sectionHeader("Playlists")
                    items(items = results.playlists, key = { "pl-${it.id.value}" }, contentType = { "playlist" }) { playlist ->
                        PlaylistRow(
                            playlist = playlist,
                            onClick = { events.onPlaylistClick(playlist.id.value) },
                        )
                    }
                }
            }
        }
    }
}

private fun androidx.compose.foundation.lazy.LazyListScope.sectionHeader(title: String) {
    item(key = "section-$title") {
        Text(
            text = title,
            style = MaterialTheme.typography.titleLarge,
            modifier = Modifier.padding(horizontal = Dimens.gutter, vertical = Dimens.gapSmall),
        )
    }
}
