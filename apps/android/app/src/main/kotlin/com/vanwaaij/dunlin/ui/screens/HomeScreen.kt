package com.vanwaaij.dunlin.ui.screens

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import com.vanwaaij.dunlin.backend.BackendResult
import com.vanwaaij.dunlin.domain.HomeFeed
import com.vanwaaij.dunlin.domain.Shelf
import com.vanwaaij.dunlin.ui.components.AlbumCard
import com.vanwaaij.dunlin.ui.components.ResultContent
import com.vanwaaij.dunlin.ui.theme.Dimens

/**
 * Home: shelves of album cards from `backend.home()`. The screen takes a value and
 * callbacks only; it never touches the backend.
 */
@Composable
fun HomeScreen(
    state: BackendResult<HomeFeed>,
    onAlbumClick: (String) -> Unit,
    onRetry: () -> Unit,
    modifier: Modifier = Modifier,
    contentPadding: PaddingValues = PaddingValues(),
) {
    ResultContent(
        result = state,
        onRetry = onRetry,
        modifier = modifier,
        isEmpty = { feed -> feed.shelves.all { it.albums.isEmpty() } },
        emptyTitle = "Nothing to show yet",
        emptyBody = "Dunlin builds Home from what you play. With AI tracks off, shelves made only of " +
            "AI-tagged releases are left out.",
    ) { feed ->
        LazyColumn(Modifier.fillMaxWidth(), contentPadding = contentPadding) {
            items(items = feed.shelves.filter { it.albums.isNotEmpty() }, key = { it.id }) { shelf ->
                ShelfRow(shelf = shelf, onAlbumClick = onAlbumClick)
            }
        }
    }
}

@Composable
private fun ShelfRow(shelf: Shelf, onAlbumClick: (String) -> Unit) {
    Column(Modifier.padding(vertical = Dimens.gapSmall)) {
        Text(
            text = shelf.title,
            style = MaterialTheme.typography.titleLarge,
            modifier = Modifier.padding(horizontal = Dimens.gutter, vertical = Dimens.gapSmall),
        )
        LazyRow(contentPadding = PaddingValues(horizontal = Dimens.gap)) {
            items(items = shelf.albums, key = { it.id.value }) { album ->
                AlbumCard(album = album, onClick = { onAlbumClick(album.id.value) })
            }
        }
    }
}
