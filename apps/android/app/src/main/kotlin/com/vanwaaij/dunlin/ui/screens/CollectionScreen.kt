package com.vanwaaij.dunlin.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import com.vanwaaij.dunlin.backend.BackendResult
import com.vanwaaij.dunlin.domain.AiFilter
import com.vanwaaij.dunlin.domain.Library
import com.vanwaaij.dunlin.domain.SortOrder
import com.vanwaaij.dunlin.domain.Track
import com.vanwaaij.dunlin.domain.TrackId
import com.vanwaaij.dunlin.domain.trackListKey
import com.vanwaaij.dunlin.ui.components.AlbumCard
import com.vanwaaij.dunlin.ui.components.ArtistRow
import com.vanwaaij.dunlin.ui.components.PlaylistRow
import com.vanwaaij.dunlin.ui.components.ResultContent
import com.vanwaaij.dunlin.ui.components.TrackRow
import com.vanwaaij.dunlin.ui.theme.Dimens

/** The four tabs of the collection page. */
enum class CollectionTab(val label: String) {
    Tracks("Tracks"),
    Albums("Albums"),
    Artists("Artists"),
    Playlists("Playlists"),
}

/** Collection: favorites, albums, artists and playlists behind a chip row. */
@Composable
fun CollectionScreen(
    state: BackendResult<Library>,
    favorites: List<Track>,
    sort: SortOrder,
    allowAi: Boolean,
    currentTrackId: TrackId?,
    tab: CollectionTab,
    onTabChange: (CollectionTab) -> Unit,
    events: TrackListEvents,
    onAlbumClick: (String) -> Unit,
    onArtistClick: (String) -> Unit,
    onPlaylistClick: (String) -> Unit,
    isRefreshing: Boolean,
    onRefresh: () -> Unit,
    modifier: Modifier = Modifier,
    contentPadding: PaddingValues = PaddingValues(),
) {
    ResultContent(
        result = state,
        onRetry = events.onRetry,
        modifier = modifier,
        isEmpty = { library ->
            library.favoriteTracks.isEmpty() && library.albums.isEmpty() &&
                library.artists.isEmpty() && library.playlists.isEmpty()
        },
        emptyTitle = "Your collection is empty",
        emptyBody = "Favourite a track or follow an artist and it shows up here.",
        isRefreshing = isRefreshing,
        onRefresh = onRefresh,
    ) { library ->
        LazyColumn(contentPadding = contentPadding) {
            item(key = "tabs") {
                LazyRow(
                    contentPadding = PaddingValues(horizontal = Dimens.gutter),
                    horizontalArrangement = Arrangement.spacedBy(Dimens.gapSmall),
                ) {
                    items(items = CollectionTab.entries, key = { it.name }, contentType = { "tab" }) { entry ->
                        FilterChip(
                            selected = entry == tab,
                            onClick = { onTabChange(entry) },
                            label = { Text(entry.label) },
                        )
                    }
                }
            }
            when (tab) {
                CollectionTab.Tracks -> {
                    item(key = "sort") {
                        TextButton(
                            onClick = events.onOpenSort,
                            modifier = Modifier.padding(horizontal = Dimens.gapSmall),
                        ) {
                            Text("Sorted by ${sort.key.label}")
                        }
                    }
                    itemsIndexed(
                        items = favorites,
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
                    if (favorites.isEmpty()) {
                        item(key = "no-favorites") { Hint("No favourite tracks yet.") }
                    }
                }

                CollectionTab.Albums -> items(items = library.albums, key = { it.id.value }, contentType = { "album" }) { album ->
                    AlbumCard(album = album, onClick = { onAlbumClick(album.id.value) })
                }

                CollectionTab.Artists -> items(items = library.artists, key = { it.id.value }, contentType = { "artist" }) { artist ->
                    ArtistRow(artist = artist, onClick = { onArtistClick(artist.id.value) })
                }

                CollectionTab.Playlists -> items(items = library.playlists, key = { it.id.value }, contentType = { "playlist" }) { playlist ->
                    PlaylistRow(playlist = playlist, onClick = { onPlaylistClick(playlist.id.value) })
                }
            }
        }
    }
}

@Composable
private fun Hint(text: String) {
    Text(
        text = text,
        style = MaterialTheme.typography.bodyMedium,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
        modifier = Modifier.padding(Dimens.gutter),
    )
}
