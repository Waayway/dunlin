package com.vanwaaij.dunlin.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.layout.ContentScale
import coil3.compose.AsyncImage
import coil3.compose.AsyncImagePainter
import com.vanwaaij.dunlin.images.CoverKind
import com.vanwaaij.dunlin.images.CoverModel
import com.vanwaaij.dunlin.images.CoverModels
import com.vanwaaij.dunlin.images.CoverPhase
import com.vanwaaij.dunlin.images.CoverPhases
import com.vanwaaij.dunlin.images.CoverSize
import com.vanwaaij.dunlin.images.ImageCounters
import com.vanwaaij.dunlin.ui.LocalCoverLoader
import com.vanwaaij.dunlin.ui.theme.Dimens

/**
 * Cover art: the real image when there is one, the gradient-and-initial placeholder
 * otherwise. The one composable every screen gets its covers from — phase 9a left this
 * doc comment saying a later phase would swap the body for a real image, and this is it.
 *
 * **No layout jump, ever.** The placeholder is drawn first, in the same box, at whatever
 * size the caller's `modifier` gives, and the image crossfades in on top of it
 * (`Motion.CROSSFADE_MS`). A failure, an empty URL and a URL the allow-list refuses all
 * leave the placeholder exactly where it was, so a list never reflows.
 *
 * The tint is derived from [id], so the same album always looks the same and a list stays
 * readable while the art is still arriving. Both the hash and the gradient are remembered:
 * this appears in every row and every card, and walking the id and allocating a `Brush` on
 * every composition of every one of them was measurable.
 *
 * [url] is a `String?`, which is what keeps the rows that take it skippable; [size] says
 * which CDN variant to ask for and [kind] which set of variants exists
 * (`images/CoverKind.kt` — asking for a size a playlist has not got is a 404 and a blank
 * square).
 */
@Composable
fun CoverArt(
    url: String?,
    id: String,
    title: String,
    modifier: Modifier = Modifier,
    shape: Shape = MaterialTheme.shapes.small,
    showInitial: Boolean = true,
    size: CoverSize = CoverSize.Row,
    kind: CoverKind = CoverKind.Standard,
) {
    val scheme = MaterialTheme.colorScheme
    val base = scheme.surfaceContainerHighest
    val brush = remember(id, base, scheme.primary) {
        Brush.linearGradient(listOf(tintFor(id, base, scheme.primary), base))
    }
    val initial = remember(title) { CoverModels.initialOf(title) }
    val loader = LocalCoverLoader.current
    val model = remember(url, initial, size, kind) { CoverModels.of(url, initial, size, kind) }
    // Counted once per rejected URL rather than on every recomposition: a grid of refused
    // covers would otherwise make the Diagnostics number a recomposition count.
    val rejection = (model as? CoverModel.Placeholder)?.reason
    LaunchedEffect(rejection) { rejection?.let(ImageCounters::rejected) }

    var phase by remember(model) {
        mutableStateOf(if (model is CoverModel.Load) CoverPhase.Loading else CoverPhase.None)
    }

    Box(
        modifier = modifier.clip(shape).background(brush),
        contentAlignment = Alignment.Center,
    ) {
        if (CoverPhases.showsInitial(phase, showInitial)) {
            Text(
                text = initial,
                style = MaterialTheme.typography.titleMedium,
                color = scheme.onSurfaceVariant,
            )
        }
        if (loader != null && model is CoverModel.Load) {
            AsyncImage(
                model = model.model,
                contentDescription = null,
                imageLoader = loader,
                modifier = Modifier.fillMaxSize(),
                contentScale = ContentScale.Crop,
                onState = { state -> phase = phaseOf(state) },
            )
        }
    }
}

/** Coil's four states, in the three this app draws differently. */
private fun phaseOf(state: AsyncImagePainter.State): CoverPhase = when (state) {
    is AsyncImagePainter.State.Success -> CoverPhase.Shown
    is AsyncImagePainter.State.Loading -> CoverPhase.Loading
    is AsyncImagePainter.State.Error -> CoverPhase.Failed
    AsyncImagePainter.State.Empty -> CoverPhase.None
}

/**
 * The 2x2 mosaic a playlist falls back to when it has no cover of its own — TIDAL builds
 * one from the first tracks, and so do we.
 *
 * [covers] is one `url to id` pair per tile, in order; fewer than two and it is a single
 * cover instead, because three quarters of an empty grid is not a picture. Each tile asks
 * for [CoverSize.Card] at most, since a tile is half the side of the whole square.
 */
@Composable
fun CoverMosaic(
    covers: List<Pair<String?, String>>,
    title: String,
    modifier: Modifier = Modifier,
    shape: Shape = MaterialTheme.shapes.small,
    kind: CoverKind = CoverKind.Standard,
) {
    if (covers.size < 2) {
        val single = covers.firstOrNull()
        CoverArt(
            url = single?.first,
            id = single?.second ?: title,
            title = title,
            modifier = modifier,
            shape = shape,
            kind = kind,
        )
        return
    }
    val four = remember(covers) { List(4) { covers[it % covers.size] } }
    val tile = remember { RoundedCornerShape(Dimens.mosaicCorner) }
    Box(modifier = modifier.clip(shape)) {
        Column(Modifier.fillMaxSize()) {
            Row(Modifier.weight(1f)) {
                MosaicTile(four[0], title, tile, kind)
                MosaicTile(four[1], title, tile, kind)
            }
            Row(Modifier.weight(1f)) {
                MosaicTile(four[2], title, tile, kind)
                MosaicTile(four[3], title, tile, kind)
            }
        }
    }
}

@Composable
private fun RowScope.MosaicTile(
    cover: Pair<String?, String>,
    title: String,
    shape: Shape,
    kind: CoverKind,
) {
    CoverArt(
        url = cover.first,
        id = cover.second,
        title = title,
        modifier = Modifier.weight(1f).fillMaxSize(),
        shape = shape,
        showInitial = false,
        size = CoverSize.Card,
        kind = kind,
    )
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
