package com.vanwaaij.dunlin.ui.components

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextOverflow
import com.vanwaaij.dunlin.domain.Playlist
import com.vanwaaij.dunlin.ui.theme.Dimens

/** A playlist in a list. Falls back to the 2x2 mosaic when there is no cover. */
@Composable
fun PlaylistRow(
    playlist: Playlist,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Row(
        modifier = modifier
            .fillMaxWidth()
            .height(Dimens.rowHeight)
            .clickable(onClick = onClick)
            .padding(horizontal = Dimens.gutter),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        PlaylistCover(playlist = playlist, modifier = Modifier.size(Dimens.rowArt))
        Box(Modifier.width(Dimens.gap))
        Column(Modifier.weight(1f)) {
            Text(
                text = playlist.title,
                style = MaterialTheme.typography.titleMedium,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            // No total duration: the core's `Playlist` carries none (TIDAL does not send
            // one with a listing) and a row has no tracks to add up. The detail page,
            // which does have them, still shows it.
            Text(
                text = playlist.creatorName
                    ?.let { "$it · ${playlist.trackCount} tracks" }
                    ?: "${playlist.trackCount} tracks",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

/**
 * A playlist's image: its own cover when it has one, otherwise a 2x2 mosaic of the first
 * four album covers in it.
 */
@Composable
fun PlaylistCover(
    playlist: Playlist,
    modifier: Modifier = Modifier,
    shape: androidx.compose.ui.graphics.Shape = MaterialTheme.shapes.small,
) {
    if (playlist.coverUrl != null) {
        CoverArt(id = playlist.id.value, title = playlist.title, modifier = modifier, shape = shape)
    } else {
        // The core sends one cover or none, never four, so the mosaic is seeded from the
        // playlist's own id: four tiles of the same generated gradient, which is what a
        // coverless playlist looked like before anyway.
        CoverMosaic(
            ids = listOf(playlist.id.value),
            title = playlist.title,
            modifier = modifier,
            shape = shape,
        )
    }
}
