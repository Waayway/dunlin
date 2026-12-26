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
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import com.vanwaaij.dunlin.backend.BackendResult
import com.vanwaaij.dunlin.domain.HomeFeed
import com.vanwaaij.dunlin.domain.Shelf
import com.vanwaaij.dunlin.ui.components.ShelfCard
import com.vanwaaij.dunlin.ui.components.LoadingShape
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
    onPlaylistClick: (String) -> Unit,
    onArtistClick: (String) -> Unit,
    onRetry: () -> Unit,
    isRefreshing: Boolean,
    onRefresh: () -> Unit,
    modifier: Modifier = Modifier,
    contentPadding: PaddingValues = PaddingValues(),
) {
    ResultContent(
        result = state,
        onRetry = onRetry,
        modifier = modifier,
        isEmpty = { feed -> feed.shelves.all { it.items.isEmpty() } },
        emptyTitle = "Nothing to show yet",
        loadingShape = LoadingShape.Cards,
        contentPadding = contentPadding,
        isRefreshing = isRefreshing,
        onRefresh = onRefresh,
        emptyBody = "Dunlin builds Home from what you play. With AI tracks off, shelves made only of " +
            "AI-tagged releases are left out.",
    ) { feed ->
        // Remembered: the filter allocated a new list on every recomposition, and a new
        // list instance is also a new (unequal) argument for the lazy list below.
        val shelves = remember(feed) { feed.shelves.filter { it.items.isNotEmpty() } }
        LazyColumn(Modifier.fillMaxWidth(), contentPadding = contentPadding) {
            items(items = shelves, key = { it.id }, contentType = { "shelf" }) { shelf ->
                ShelfRow(
                    shelf = shelf,
                    onAlbumClick = onAlbumClick,
                    onPlaylistClick = onPlaylistClick,
                    onArtistClick = onArtistClick,
                )
            }
        }
    }
}

@Composable
private fun ShelfRow(
    shelf: Shelf,
    onAlbumClick: (String) -> Unit,
    onPlaylistClick: (String) -> Unit,
    onArtistClick: (String) -> Unit,
) {
    Column(Modifier.padding(vertical = Dimens.gapSmall)) {
        Text(
            text = shelf.title,
            style = MaterialTheme.typography.titleLarge,
            modifier = Modifier.padding(horizontal = Dimens.gutter, vertical = Dimens.gapSmall),
        )
        LazyRow(contentPadding = PaddingValues(horizontal = Dimens.gap)) {
            items(items = shelf.items, key = { it.key }, contentType = { it::class }) { item ->
                ShelfCard(
                    item = item,
                    onAlbumClick = onAlbumClick,
                    onPlaylistClick = onPlaylistClick,
                    onArtistClick = onArtistClick,
                )
            }
        }
    }
}
