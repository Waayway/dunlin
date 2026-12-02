package com.vanwaaij.dunlin.ui.screens.equalizer

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.unit.Dp
import com.vanwaaij.dunlin.domain.BandKind
import com.vanwaaij.dunlin.ui.theme.DesktopSizes

/**
 * The five filter kinds, each drawn as the shape of its own response: a bell, a step up on
 * the left, a step up on the right, and the two falling slopes. Original artwork — a
 * handful of [Path] curves, not an icon traced from anywhere — and the same *meaning* as
 * the desktop's five SVGs (`assets/icons/eq-*.svg`), because the thing being drawn is the
 * filter's response and there is only one honest picture of that.
 *
 * `Canvas` rather than vector drawables so the glyph is one file with the shapes next to
 * each other, scales to any button size, and takes the button's own content colour.
 */
@Composable
fun EqFilterGlyph(
    kind: BandKind,
    color: Color,
    modifier: Modifier = Modifier,
    size: Dp = DesktopSizes.iconSizeLarge,
) {
    Canvas(modifier.size(size)) { drawFilterGlyph(kind, color) }
}

/** The glyph, in whatever space the caller has. Split out so the graph can reuse it. */
fun DrawScope.drawFilterGlyph(kind: BandKind, color: Color) {
    val stroke = Stroke(width = size.minDimension * STROKE_FRACTION)
    drawPath(path = glyphPath(size, kind), color = color, style = stroke)
}

private fun glyphPath(size: Size, kind: BandKind): Path {
    val w = size.width
    val h = size.height
    // The flat line sits at two thirds down, so a rise has room above it and a fall has
    // room below — the same asymmetry the desktop glyphs use.
    val flat = h * 0.66f
    val high = h * 0.22f
    val low = h * 0.94f
    return Path().apply {
        when (kind) {
            BandKind.Peak -> {
                moveTo(0f, flat)
                lineTo(w * 0.22f, flat)
                cubicTo(w * 0.36f, flat, w * 0.38f, high, w * 0.5f, high)
                cubicTo(w * 0.62f, high, w * 0.64f, flat, w * 0.78f, flat)
                lineTo(w, flat)
            }

            BandKind.LowShelf -> {
                moveTo(0f, high)
                lineTo(w * 0.26f, high)
                cubicTo(w * 0.44f, high, w * 0.5f, flat, w * 0.68f, flat)
                lineTo(w, flat)
            }

            BandKind.HighShelf -> {
                moveTo(0f, flat)
                lineTo(w * 0.32f, flat)
                cubicTo(w * 0.5f, flat, w * 0.56f, high, w * 0.74f, high)
                lineTo(w, high)
            }

            // A low-pass passes the low frequencies: flat, then down on the right.
            BandKind.LowPass -> {
                moveTo(0f, flat)
                lineTo(w * 0.44f, flat)
                cubicTo(w * 0.62f, flat, w * 0.68f, low, w * 0.9f, low)
                lineTo(w, low)
            }

            BandKind.HighPass -> {
                moveTo(0f, low)
                lineTo(w * 0.1f, low)
                cubicTo(w * 0.32f, low, w * 0.38f, flat, w * 0.56f, flat)
                lineTo(w, flat)
            }
        }
    }
}

/** How thick the glyph's line is, relative to the button — 2 dp at a 20 dp icon. */
private const val STROKE_FRACTION = 0.1f
