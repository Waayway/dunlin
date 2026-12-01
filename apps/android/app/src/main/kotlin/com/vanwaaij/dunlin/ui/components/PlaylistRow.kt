package com.vanwaaij.dunlin.ui.components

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
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.text.style.TextOverflow
import com.vanwaaij.dunlin.domain.Playlist
import com.vanwaaij.dunlin.images.CoverKind
import com.vanwaaij.dunlin.images.CoverSize
import com.vanwaaij.dunlin.images.PlaylistMosaics
import com.vanwaaij.dunlin.ui.motion.pressScaleClickable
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
            .pressScaleClickable(onClick)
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
 * A playlist's image **in a list**: its own cover when it has one, the gradient placeholder
 * when it has not.
 *
 * Deliberately *not* a mosaic here. TIDAL builds a 2x2 from the first tracks, and so does
 * [PlaylistMosaic] — but only where the tracks are already in hand. Building one for a row
 * would mean one extra request per coverless playlist in a scrolling list, which is the
 * kind of thing that makes a library screen feel broken on a train.
 *
 * `playlist.coverUrl` is already the best cover TIDAL has for this playlist: the Rust
 * mapping (`crates/tidal-api/src/mapping/playlist.rs`) picks `customImageUrl` first, then
 * `squareImage`, then nothing — so there is no second field for Kotlin to prefer.
 */
@Composable
fun PlaylistCover(
    playlist: Playlist,
    modifier: Modifier = Modifier,
    shape: Shape = MaterialTheme.shapes.small,
    size: CoverSize = CoverSize.Row,
) {
    CoverArt(
        url = playlist.coverUrl,
        id = playlist.id.value,
        title = playlist.title,
        modifier = modifier,
        shape = shape,
        size = size,
        kind = CoverKind.Playlist,
    )
}

/**
 * A playlist's image **where its tracks are known**: its own cover when it has one,
 * otherwise the 2x2 mosaic of the first four distinct track covers, which is what TIDAL
 * itself shows for a playlist with no art of its own.
 *
 * [trackCovers] is already-loaded data — the playlist detail page's track list, or the
 * player's context queue. Nothing here fetches anything to build it; see
 * [PlaylistMosaics.distinctCovers] for how four are chosen out of a few hundred.
 */
@Composable
fun PlaylistMosaic(
    playlist: Playlist,
    trackCovers: List<Pair<String?, String>>,
    modifier: Modifier = Modifier,
    shape: Shape = MaterialTheme.shapes.small,
    size: CoverSize = CoverSize.Header,
) {
    if (playlist.coverUrl != null || trackCovers.size < 2) {
        PlaylistCover(playlist = playlist, modifier = modifier, shape = shape, size = size)
        return
    }
    // The tiles are album covers, not playlist covers, so the Standard size set applies.
    CoverMosaic(
        covers = trackCovers,
        title = playlist.title,
        modifier = modifier,
        shape = shape,
        kind = CoverKind.Standard,
    )
}
