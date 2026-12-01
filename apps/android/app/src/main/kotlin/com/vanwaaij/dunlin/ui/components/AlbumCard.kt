package com.vanwaaij.dunlin.ui.components

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextOverflow
import com.vanwaaij.dunlin.domain.Album
import com.vanwaaij.dunlin.images.CoverSize
import com.vanwaaij.dunlin.ui.motion.Motion
import com.vanwaaij.dunlin.ui.motion.pressScaleClickable
import com.vanwaaij.dunlin.ui.theme.Dimens

/** A card on a Home shelf or in a grid: square cover, title, artist. */
@Composable
fun AlbumCard(
    album: Album,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier = modifier
            .width(Dimens.albumCard)
            .pressScaleClickable(onClick, Motion.Scale.CARD_PRESS)
            .padding(Dimens.gapTiny),
    ) {
        CoverArt(
            url = album.coverUrl,
            id = album.id.value,
            title = album.title,
            modifier = Modifier.fillMaxWidth().aspectRatio(1f),
            shape = MaterialTheme.shapes.medium,
            size = CoverSize.Card,
        )
        Text(
            text = album.title,
            style = MaterialTheme.typography.titleMedium,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.padding(top = Dimens.gapSmall),
        )
        Text(
            text = album.artistName,
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}
