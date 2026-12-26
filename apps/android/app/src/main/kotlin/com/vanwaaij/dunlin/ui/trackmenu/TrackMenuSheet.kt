@file:OptIn(androidx.compose.material3.ExperimentalMaterial3Api::class)

package com.vanwaaij.dunlin.ui.trackmenu

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Album
import androidx.compose.material.icons.filled.LibraryAdd
import androidx.compose.material.icons.filled.Person
import androidx.compose.material.icons.filled.PlaylistAdd
import androidx.compose.material.icons.filled.PlaylistPlay
import androidx.compose.material.icons.filled.QueueMusic
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.ListItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import com.vanwaaij.dunlin.backend.BackendResult
import com.vanwaaij.dunlin.domain.Playlist
import com.vanwaaij.dunlin.domain.PlaylistId
import com.vanwaaij.dunlin.domain.Track
import com.vanwaaij.dunlin.ui.components.PressableIconButton
import com.vanwaaij.dunlin.ui.components.clickableRow
import com.vanwaaij.dunlin.ui.theme.Dimens

/**
 * D-21: the long-press/"more" menu for a track, with the same entries and wording as the
 * desktop's `menu_state::items` — "Play next", "Add to queue", "Add to playlist…", "Go to
 * album", "Go to artist". Favourite, share and block stay desktop-only: the FFI has no
 * share link or block list for a shell to call yet.
 */
@Composable
fun TrackMenuSheet(
    track: Track,
    playlists: BackendResult<List<Playlist>>,
    onDismiss: () -> Unit,
    onPlayNext: () -> Unit,
    onAddToQueue: () -> Unit,
    onOpenPlaylistPicker: () -> Unit,
    onAddToPlaylist: (PlaylistId) -> Unit,
    onGoToAlbum: () -> Unit,
    onGoToArtist: () -> Unit,
) {
    var showPlaylists by remember(track.id) { mutableStateOf(false) }
    ModalBottomSheet(onDismissRequest = onDismiss, sheetState = rememberModalBottomSheetState()) {
        if (showPlaylists) {
            PlaylistPicker(
                playlists = playlists,
                onBack = { showPlaylists = false },
                onSelect = onAddToPlaylist,
            )
        } else {
            Column(Modifier.padding(bottom = Dimens.gapLarge)) {
                TrackMenuHeading(track)
                ListItem(
                    headlineContent = { Text("Play next") },
                    leadingContent = { Icon(Icons.Filled.PlaylistPlay, contentDescription = null) },
                    modifier = Modifier.clickableRow(onPlayNext),
                )
                ListItem(
                    headlineContent = { Text("Add to queue") },
                    leadingContent = { Icon(Icons.Filled.QueueMusic, contentDescription = null) },
                    modifier = Modifier.clickableRow(onAddToQueue),
                )
                ListItem(
                    headlineContent = { Text("Add to playlist…") },
                    leadingContent = { Icon(Icons.Filled.PlaylistAdd, contentDescription = null) },
                    modifier = Modifier.clickableRow {
                        showPlaylists = true
                        onOpenPlaylistPicker()
                    },
                )
                ListItem(
                    headlineContent = { Text("Go to album") },
                    leadingContent = { Icon(Icons.Filled.Album, contentDescription = null) },
                    modifier = Modifier.clickableRow(onGoToAlbum),
                )
                ListItem(
                    headlineContent = { Text("Go to artist") },
                    leadingContent = { Icon(Icons.Filled.Person, contentDescription = null) },
                    modifier = Modifier.clickableRow(onGoToArtist),
                )
            }
        }
    }
}

@Composable
private fun TrackMenuHeading(track: Track) {
    Column(Modifier.fillMaxWidth().padding(horizontal = Dimens.gutter, vertical = Dimens.gapSmall)) {
        Text(
            text = track.title,
            style = MaterialTheme.typography.titleMedium,
            textAlign = TextAlign.Center,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.fillMaxWidth(),
        )
        Text(
            text = track.artistName,
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            textAlign = TextAlign.Center,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.fillMaxWidth(),
        )
    }
}

@Composable
private fun PlaylistPicker(
    playlists: BackendResult<List<Playlist>>,
    onBack: () -> Unit,
    onSelect: (PlaylistId) -> Unit,
) {
    Column(Modifier.padding(bottom = Dimens.gapLarge)) {
        ListItem(
            headlineContent = { Text("Add to playlist", style = MaterialTheme.typography.titleMedium) },
            leadingContent = {
                PressableIconButton(onClick = onBack) {
                    Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "Back")
                }
            },
        )
        when (playlists) {
            BackendResult.Loading -> CircularProgressIndicator(
                modifier = Modifier.padding(Dimens.gutter).size(Dimens.gapLarge),
            )

            is BackendResult.Failed -> Text(
                text = "Couldn't load your playlists: ${playlists.message}",
                style = MaterialTheme.typography.bodyMedium,
                modifier = Modifier.padding(Dimens.gutter),
            )

            is BackendResult.Ok -> playlists.value.forEach { playlist ->
                ListItem(
                    headlineContent = { Text(playlist.title) },
                    leadingContent = { Icon(Icons.Filled.LibraryAdd, contentDescription = null) },
                    modifier = Modifier.clickableRow { onSelect(playlist.id) },
                )
            }
        }
    }
}
