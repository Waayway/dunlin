package com.vanwaaij.dunlin.ui.components

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Shuffle
import androidx.compose.material.icons.filled.Sort
import androidx.compose.material3.Button
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextAlign
import com.vanwaaij.dunlin.images.CoverSize
import com.vanwaaij.dunlin.ui.theme.Dimens

/**
 * The header of an album, artist or playlist page: cover, title, subtitle, and the
 * play / shuffle / sort row. One composable so the three detail pages look identical.
 */
@Composable
fun DetailHeader(
    coverUrl: String?,
    coverId: String,
    title: String,
    subtitle: String,
    onPlay: () -> Unit,
    onShuffle: () -> Unit,
    modifier: Modifier = Modifier,
    onSort: (() -> Unit)? = null,
    cover: (@Composable (Modifier) -> Unit)? = null,
) {
    Column(
        modifier = modifier.fillMaxWidth().padding(Dimens.gutter),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        val coverModifier = Modifier.size(Dimens.detailHeaderArt)
        if (cover != null) {
            cover(coverModifier)
        } else {
            CoverArt(
                url = coverUrl,
                id = coverId,
                title = title,
                modifier = coverModifier,
                shape = MaterialTheme.shapes.medium,
                size = CoverSize.Header,
            )
        }
        Text(
            text = title,
            style = MaterialTheme.typography.headlineMedium,
            textAlign = TextAlign.Center,
            modifier = Modifier.padding(top = Dimens.gap),
        )
        Text(
            text = subtitle,
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            textAlign = TextAlign.Center,
        )
        Row(
            modifier = Modifier.padding(top = Dimens.gap),
            horizontalArrangement = Arrangement.spacedBy(Dimens.gapSmall),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Button(onClick = onPlay) {
                Icon(Icons.Filled.PlayArrow, contentDescription = null)
                Box(Modifier.size(Dimens.gapTiny))
                Text("Play")
            }
            OutlinedButton(onClick = onShuffle) {
                Icon(Icons.Filled.Shuffle, contentDescription = null)
                Box(Modifier.size(Dimens.gapTiny))
                Text("Shuffle")
            }
            if (onSort != null) {
                TextButton(onClick = onSort) {
                    Icon(Icons.Filled.Sort, contentDescription = null)
                    Box(Modifier.size(Dimens.gapTiny))
                    Text("Sort")
                }
            }
        }
    }
}
