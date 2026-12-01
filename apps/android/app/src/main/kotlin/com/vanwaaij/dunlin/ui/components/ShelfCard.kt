package com.vanwaaij.dunlin.ui.components

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import com.vanwaaij.dunlin.domain.HomeItem
import com.vanwaaij.dunlin.images.CoverSize
import com.vanwaaij.dunlin.ui.motion.Motion
import com.vanwaaij.dunlin.ui.motion.pressScaleClickable
import com.vanwaaij.dunlin.ui.theme.Dimens

/**
 * One card on a Home shelf. A TIDAL shelf holds albums, playlists or artists, so the row
 * needs three shapes: the album card as it always was, the same card with the playlist's
 * mosaic fallback, and a round avatar for an artist.
 *
 * Same width, same cover size and same two text styles in all three, so a mixed shelf
 * still scrolls as one row.
 */
@Composable
fun ShelfCard(
    item: HomeItem,
    onAlbumClick: (String) -> Unit,
    onPlaylistClick: (String) -> Unit,
    onArtistClick: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    when (item) {
        is HomeItem.AlbumItem ->
            AlbumCard(
                album = item.album,
                onClick = { onAlbumClick(item.album.id.value) },
                modifier = modifier,
            )

        is HomeItem.PlaylistItem ->
            CardColumn(
                title = item.playlist.title,
                subtitle = item.playlist.creatorName ?: "Playlist",
                onClick = { onPlaylistClick(item.playlist.id.value) },
                modifier = modifier,
            ) { coverModifier ->
                PlaylistCover(
                    playlist = item.playlist,
                    modifier = coverModifier,
                    shape = MaterialTheme.shapes.medium,
                    size = CoverSize.Card,
                )
            }

        is HomeItem.ArtistItem ->
            CardColumn(
                title = item.artist.name,
                subtitle = "Artist",
                onClick = { onArtistClick(item.artist.id.value) },
                centered = true,
                modifier = modifier,
            ) { coverModifier ->
                CoverArt(
                    url = item.artist.pictureUrl,
                    id = item.artist.id.value,
                    title = item.artist.name,
                    modifier = coverModifier,
                    shape = CircleShape,
                    size = CoverSize.Card,
                )
            }
    }
}

@Composable
private fun CardColumn(
    title: String,
    subtitle: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    centered: Boolean = false,
    cover: @Composable (Modifier) -> Unit,
) {
    val align = if (centered) TextAlign.Center else TextAlign.Start
    Column(
        modifier = modifier
            .width(Dimens.albumCard)
            .pressScaleClickable(onClick, Motion.Scale.CARD_PRESS)
            .padding(Dimens.gapTiny),
    ) {
        cover(Modifier.fillMaxWidth().aspectRatio(1f))
        Text(
            text = title,
            style = MaterialTheme.typography.titleMedium,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            textAlign = align,
            modifier = Modifier.fillMaxWidth().padding(top = Dimens.gapSmall),
        )
        Text(
            text = subtitle,
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            textAlign = align,
            modifier = Modifier.fillMaxWidth(),
        )
    }
}
