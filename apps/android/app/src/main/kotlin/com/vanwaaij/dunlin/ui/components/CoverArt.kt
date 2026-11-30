package com.vanwaaij.dunlin.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import com.vanwaaij.dunlin.ui.theme.Dimens

/**
 * Cover art placeholder. Phase 9a has no image loader on purpose: there is no network and
 * no account on the build host, and the fixture coverUrls do not resolve. Phase 8 swaps the
 * body of this one composable for a real image (cover art may be cached: decision D2) and
 * every screen inherits it.
 *
 * The tint is derived from the id, so the same album always looks the same and a list stays
 * readable while the real art is missing.
 *
 * Both the hash and the gradient are remembered: this composable appears in every list row
 * and every card, and it used to walk the id string and allocate a `Brush` on every
 * composition of every one of them.
 */
@Composable
fun CoverArt(
    id: String,
    title: String,
    modifier: Modifier = Modifier,
    shape: Shape = MaterialTheme.shapes.small,
    showInitial: Boolean = true,
) {
    val scheme = MaterialTheme.colorScheme
    val base = scheme.surfaceContainerHighest
    val brush = remember(id, base, scheme.primary) {
        Brush.linearGradient(listOf(tintFor(id, base, scheme.primary), base))
    }
    Box(
        modifier = modifier.clip(shape).background(brush),
        contentAlignment = Alignment.Center,
    ) {
        if (showInitial) {
            Text(
                text = remember(title) { title.take(1).uppercase() },
                style = MaterialTheme.typography.titleMedium,
                color = scheme.onSurfaceVariant,
            )
        }
    }
}

/** The 2x2 mosaic a playlist falls back to when it has no cover of its own. */
@Composable
fun CoverMosaic(
    ids: List<String>,
    title: String,
    modifier: Modifier = Modifier,
    shape: Shape = MaterialTheme.shapes.small,
) {
    if (ids.size < 2) {
        CoverArt(id = ids.firstOrNull() ?: title, title = title, modifier = modifier, shape = shape)
        return
    }
    val four = remember(ids) { List(4) { ids[it % ids.size] } }
    val tile = remember { RoundedCornerShape(Dimens.mosaicCorner) }
    Box(modifier = modifier.clip(shape)) {
        Column(Modifier.fillMaxSize()) {
            Row(Modifier.weight(1f)) {
                CoverArt(four[0], title, Modifier.weight(1f).fillMaxSize(), tile, showInitial = false)
                CoverArt(four[1], title, Modifier.weight(1f).fillMaxSize(), tile, showInitial = false)
            }
            Row(Modifier.weight(1f)) {
                CoverArt(four[2], title, Modifier.weight(1f).fillMaxSize(), tile, showInitial = false)
                CoverArt(four[3], title, Modifier.weight(1f).fillMaxSize(), tile, showInitial = false)
            }
        }
    }
}

private fun tintFor(id: String, base: Color, accent: Color): Color {
    val hash = id.fold(7) { acc, c -> acc * 31 + c.code }
    val mix = ((hash and 0x7fffffff) % 60) / 100f + 0.15f
    return Color(
        red = base.red + (accent.red - base.red) * mix,
        green = base.green + (accent.green - base.green) * mix,
        blue = base.blue + (accent.blue - base.blue) * mix,
        alpha = 1f,
    )
}
