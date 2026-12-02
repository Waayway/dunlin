package com.vanwaaij.dunlin.ui.screens.equalizer

import androidx.compose.foundation.Canvas
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import com.vanwaaij.dunlin.domain.OutputKind
import com.vanwaaij.dunlin.domain.label

/**
 * A glyph per output kind: a speaker cone, a headband, a Bluetooth rune, a USB plug, a car
 * and a plain dot. Drawn as `Canvas` paths — original artwork, a few lines each, which is
 * cheaper than six vector drawables and keeps the six shapes side by side where their
 * weights can be matched.
 *
 * The content description is the kind's own label, so the Output row reads as "Bluetooth,
 * Output: Car (Bluetooth)" to a screen reader rather than as an unnamed decoration.
 */
@Composable
fun EqOutputKindIcon(
    kind: OutputKind,
    modifier: Modifier = Modifier,
    color: Color = MaterialTheme.colorScheme.onSurfaceVariant,
) {
    Canvas(modifier.semantics { contentDescription = kind.label }) {
        val stroke = Stroke(width = size.minDimension * STROKE_FRACTION)
        val w = size.width
        val h = size.height
        when (kind) {
            // A box with a cone: the universal speaker.
            OutputKind.Speaker -> {
                drawRect(
                    color = color,
                    topLeft = Offset(w * 0.28f, h * 0.1f),
                    size = Size(w * 0.44f, h * 0.8f),
                    style = stroke,
                )
                drawCircle(color = color, radius = w * 0.13f, center = Offset(w * 0.5f, h * 0.62f), style = stroke)
                drawCircle(color = color, radius = w * 0.05f, center = Offset(w * 0.5f, h * 0.26f))
            }

            // A headband over two earcups.
            OutputKind.Wired -> {
                drawArc(
                    color = color,
                    startAngle = 180f,
                    sweepAngle = 180f,
                    useCenter = false,
                    topLeft = Offset(w * 0.15f, h * 0.18f),
                    size = Size(w * 0.7f, h * 0.6f),
                    style = stroke,
                )
                listOf(w * 0.18f, w * 0.82f).forEach { x ->
                    drawRect(
                        color = color,
                        topLeft = Offset(x - w * 0.08f, h * 0.48f),
                        size = Size(w * 0.16f, h * 0.34f),
                        style = stroke,
                    )
                }
            }

            // The Bluetooth rune: a vertical stem with two bow-ties.
            OutputKind.Bluetooth -> {
                val path = Path().apply {
                    moveTo(w * 0.5f, h * 0.08f)
                    lineTo(w * 0.5f, h * 0.92f)
                    moveTo(w * 0.5f, h * 0.08f)
                    lineTo(w * 0.76f, h * 0.3f)
                    lineTo(w * 0.28f, h * 0.68f)
                    moveTo(w * 0.28f, h * 0.32f)
                    lineTo(w * 0.76f, h * 0.7f)
                    lineTo(w * 0.5f, h * 0.92f)
                }
                drawPath(path, color = color, style = stroke)
            }

            // A plug: a stem, a fork and a square pad.
            OutputKind.Usb -> {
                val path = Path().apply {
                    moveTo(w * 0.5f, h * 0.92f)
                    lineTo(w * 0.5f, h * 0.3f)
                    moveTo(w * 0.5f, h * 0.52f)
                    lineTo(w * 0.74f, h * 0.34f)
                    moveTo(w * 0.5f, h * 0.66f)
                    lineTo(w * 0.28f, h * 0.48f)
                }
                drawPath(path, color = color, style = stroke)
                drawCircle(color = color, radius = w * 0.08f, center = Offset(w * 0.5f, h * 0.2f))
                drawRect(color = color, topLeft = Offset(w * 0.2f, h * 0.38f), size = Size(w * 0.14f, h * 0.14f))
            }

            // A car from the side: a cabin on a body, on two wheels.
            OutputKind.Car -> {
                val body = Path().apply {
                    moveTo(w * 0.08f, h * 0.66f)
                    lineTo(w * 0.18f, h * 0.42f)
                    lineTo(w * 0.68f, h * 0.42f)
                    lineTo(w * 0.86f, h * 0.58f)
                    lineTo(w * 0.92f, h * 0.66f)
                    lineTo(w * 0.08f, h * 0.66f)
                    close()
                }
                drawPath(body, color = color, style = stroke)
                listOf(w * 0.3f, w * 0.72f).forEach { x ->
                    drawCircle(color = color, radius = w * 0.1f, center = Offset(x, h * 0.72f), style = stroke)
                }
            }

            OutputKind.Other -> drawCircle(
                color = color,
                radius = w * 0.3f,
                center = Rect(Offset.Zero, size).center,
                style = stroke,
            )
        }
    }
}

/** 2 dp of line at a 24 dp icon — the weight the rest of the app's glyphs carry. */
private const val STROKE_FRACTION = 0.085f
