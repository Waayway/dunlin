package com.vanwaaij.dunlin.ui.screens.equalizer

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculateCentroidSize
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.toSize
import androidx.compose.ui.unit.sp
import com.vanwaaij.dunlin.domain.EqLimits
import com.vanwaaij.dunlin.domain.EqPoint
import com.vanwaaij.dunlin.ui.motion.rememberHaptics
import com.vanwaaij.dunlin.ui.theme.DesktopPalette
import com.vanwaaij.dunlin.ui.theme.DesktopSizes
import com.vanwaaij.dunlin.ui.theme.Dimens
import com.vanwaaij.dunlin.ui.theme.LocalDesktopPalette
import com.vanwaaij.dunlin.ui.theme.eqPointColors
import kotlin.math.pow
import kotlin.math.roundToInt

/**
 * The graph: a log frequency axis (20 Hz–20 kHz, gridlines at 100 Hz / 1 kHz / 10 kHz), a
 * ±15 dB vertical axis, the combined response curve filled lightly underneath, one
 * numbered coloured handle per point, and the selected point's Q bandwidth shaded.
 *
 * Everything positional comes from [EqAxis], which is pure and unit-tested; this file only
 * multiplies a fraction by a pixel size. The curve itself is [EqualizerState.curveDb] — the
 * core's own `eq_response_curve`, i.e. the exact response the engine's filters produce —
 * so what is drawn is what plays.
 *
 * **Touch.** One `pointerInput` for taps and one for drags, plus a pinch:
 * - **drag a handle** moves its frequency (x) and gain (y);
 * - **drag the curve** grabs the nearest point *by frequency*, like the desktop's
 *   curve-grab, so a finger does not have to find a 14 dp dot;
 * - **double-tap a handle** flattens it;
 * - **long-press empty space** adds a point there (and the panel has a visible "Add point"
 *   button, because a long-press is not discoverable);
 * - **pinch over the graph** changes the selected point's Q — the gesture is the right
 *   shape for "wider / narrower", and the Q slider below is the reliable way.
 *
 * The hit radius is [Dimens.touchTarget] (48 dp, Material's floor) converted *per axis*, so
 * the target is round in dp rather than round in fractions of a non-square canvas.
 */
@Composable
fun EqGraph(
    state: EqualizerState,
    onSelect: (Int) -> Unit,
    onDrag: (index: Int, hz: Float, gainDb: Float) -> Unit,
    onFlatten: (Int) -> Unit,
    onAdd: (hz: Float, gainDb: Float) -> Unit,
    onQ: (index: Int, q: Float) -> Unit,
    modifier: Modifier = Modifier,
) {
    val palette = LocalDesktopPalette.current
    val colors = palette.eqPointColors
    val measurer = rememberTextMeasurer()
    val density = LocalDensity.current
    val haptics = rememberHaptics()
    val latest by rememberUpdatedState(state)

    // One drag at a time; remembered across events because a drag is a sequence.
    var dragging by remember { mutableStateOf<Int?>(null) }

    Canvas(
        modifier = modifier
            .fillMaxWidth()
            .height(DesktopSizes.eqGraphHeight)
            .semantics {
                contentDescription = "Equalizer curve with ${latest.points.size} points. " +
                    EqCopy.GRAPH_HELP
            }
            .pointerInput(Unit) {
                detectTapGestures(
                    onTap = { at ->
                        val hit = latest.hit(at, size.toSize(), density.density)
                        if (hit != null) onSelect(hit)
                    },
                    onDoubleTap = { at ->
                        latest.hit(at, size.toSize(), density.density)?.let { index ->
                            onSelect(index)
                            onFlatten(index)
                        }
                    },
                    onLongPress = { at ->
                        if (latest.hit(at, size.toSize(), density.density) == null && latest.canAddPoint) {
                            haptics.tick()
                            val canvas = size.toSize()
                            onAdd(
                                EqAxis.fractionToHz(at.x / canvas.width),
                                EqAxis.fractionToDb(at.y / canvas.height),
                            )
                        }
                    },
                )
            }
            .pointerInput(Unit) {
                awaitEachGesture {
                    val down = awaitFirstDown(requireUnconsumed = false)
                    val canvas = size.toSize()
                    val grabbed = latest.grab(down.position, canvas, density.density)
                    if (grabbed != null) {
                        dragging = grabbed
                        onSelect(grabbed)
                    }
                    var pinchFrom = 0f
                    while (true) {
                        val event = awaitPointerEvent(PointerEventPass.Main)
                        val pressed = event.changes.filter { it.pressed }
                        if (pressed.isEmpty()) break
                        if (pressed.size >= 2) {
                            // Two fingers: spread = wider band (lower Q), pinch = narrower.
                            val span = event.calculateCentroidSize(useCurrent = true)
                            if (pinchFrom == 0f) pinchFrom = span
                            val index = dragging ?: latest.selected
                            latest.points.getOrNull(index)?.let { point ->
                                if (span > 0f && pinchFrom > 0f) {
                                    onQ(index, nextQ(point.q, pinchFrom, span))
                                    pinchFrom = span
                                }
                            }
                            continue
                        }
                        pinchFrom = 0f
                        val change = pressed.first()
                        if (!change.positionChanged()) continue
                        val index = dragging ?: continue
                        change.consume()
                        onDrag(
                            index,
                            EqAxis.fractionToHz(change.position.x / canvas.width),
                            EqAxis.fractionToDb(change.position.y / canvas.height),
                        )
                    }
                    dragging = null
                }
            },
    ) {
        drawGrid(palette, measurer)
        state.selectedPoint?.let { drawQShade(it, palette) }
        drawCurve(state.curveDb, palette)
        state.points.forEachIndexed { index, point ->
            drawHandle(
                index = index,
                point = point,
                y = state.handleYFraction(point),
                color = colors[index.mod(colors.size)],
                selected = index == state.selected,
                palette = palette,
                measurer = measurer,
            )
        }
    }
}

/**
 * How much a pinch moves Q. Multiplicative, like the desktop's x1.1 stepper, because Q
 * spans a 100x range: a fixed step would be imperceptible at 10 and violent at 0.1.
 * Spreading the fingers widens the band, which *lowers* Q — the shape on screen follows
 * the fingers, which is the only mapping a thumb can predict.
 */
private fun nextQ(current: Float, from: Float, to: Float): Float {
    if (from <= 0f || to <= 0f) return current
    return (current * (from / to)).coerceIn(EqLimits.MIN_Q, EqLimits.MAX_Q)
}

/** The nearest handle to `at`, within a 48 dp radius; null when the touch is in free space. */
private fun EqualizerState.hit(at: Offset, canvas: Size, density: Float): Int? {
    if (canvas.width <= 0f || canvas.height <= 0f) return null
    val radius = Dimens.touchTarget.value * density / 2f
    return EqAxis.nearest(
        positions = handleFractions.map { (x, y) -> x * canvas.width to y * canvas.height },
        at = at.x to at.y,
        maxDistance = radius,
    )
}

/**
 * Which point a drag starting at `at` moves: the handle under the finger, or — if the
 * finger landed on the drawn curve instead — the point nearest that x by frequency. The
 * desktop's curve-grab, which matters more on a phone than it does with a mouse.
 */
private fun EqualizerState.grab(at: Offset, canvas: Size, density: Float): Int? {
    hit(at, canvas, density)?.let { return it }
    if (canvas.width <= 0f || canvas.height <= 0f || points.isEmpty()) return null
    val x = at.x / canvas.width
    val curveY = EqAxis.curveYFraction(curveDb, x) ?: return null
    val slop = Dimens.touchTarget.value * density / 2f / canvas.height
    if (!EqAxis.nearCurve(at.y / canvas.height, curveY, slop)) return null
    return EqAxis.nearestByX(points.map { EqAxis.hzToFraction(it.frequencyHz) }, x)
}

private fun DrawScope.drawGrid(palette: DesktopPalette, measurer: TextMeasurer) {
    val hairline = Dimens.hairline.toPx()
    EqAxis.GRIDLINES_DB.forEach { db ->
        val y = EqAxis.dbToFraction(db) * size.height
        drawLine(
            color = if (db == 0f) palette.border else palette.border.copy(alpha = GRID_ALPHA),
            start = Offset(0f, y),
            end = Offset(size.width, y),
            strokeWidth = hairline,
        )
    }
    EqAxis.GRIDLINES_HZ.forEach { hz ->
        val x = EqAxis.hzToFraction(hz) * size.width
        drawLine(
            color = palette.border.copy(alpha = GRID_ALPHA),
            start = Offset(x, 0f),
            end = Offset(x, size.height),
            strokeWidth = hairline,
        )
        val label = measurer.measure(EqCopy.hz(hz), TextStyle(color = palette.textMuted, fontSize = LABEL_SP))
        drawText(
            textLayoutResult = label,
            topLeft = Offset(
                x = (x + LABEL_GAP.toPx()).coerceAtMost(size.width - label.size.width),
                y = size.height - label.size.height - LABEL_GAP.toPx(),
            ),
        )
    }
    // +15 / −15, at the top-left and bottom-left, so the dB axis is readable with no room
    // for a full axis gutter.
    listOf(EqLimits.MAX_GAIN_DB to 0f, EqLimits.MIN_GAIN_DB to 1f).forEach { (db, fraction) ->
        val text = measurer.measure(
            "${if (db > 0) "+" else ""}${db.roundToInt()}",
            TextStyle(color = palette.textMuted, fontSize = LABEL_SP),
        )
        drawText(
            textLayoutResult = text,
            topLeft = Offset(
                x = LABEL_GAP.toPx(),
                y = fraction * (size.height - text.size.height),
            ),
        )
    }
}

/** The combined response: a stroked line with a light fill down to the 0 dB gridline. */
private fun DrawScope.drawCurve(curveDb: List<Double>, palette: DesktopPalette) {
    if (curveDb.size < 2) return
    val line = Path()
    curveDb.forEachIndexed { index, db ->
        val x = index.toFloat() / (curveDb.size - 1) * size.width
        val y = EqAxis.dbToFraction(db.toFloat()) * size.height
        if (index == 0) line.moveTo(x, y) else line.lineTo(x, y)
    }
    val fill = Path().apply {
        addPath(line)
        lineTo(size.width, EqAxis.dbToFraction(0f) * size.height)
        lineTo(0f, EqAxis.dbToFraction(0f) * size.height)
        close()
    }
    drawPath(fill, color = palette.accent.copy(alpha = FILL_ALPHA))
    drawPath(line, color = palette.accent, style = Stroke(width = CURVE_STROKE.toPx()))
}

/** The selected point's −3 dB bandwidth, as a faint band around its centre frequency. */
private fun DrawScope.drawQShade(point: EqPoint, palette: DesktopPalette) {
    val octaves = EqAxis.qBandwidthOctaves(point.q)
    if (octaves <= 0f) return
    val halfWidth = 2.0.pow(octaves / 2.0).toFloat()
    val lowHz = point.frequencyHz / halfWidth
    val highHz = point.frequencyHz * halfWidth
    val left = EqAxis.hzToFraction(lowHz) * size.width
    val right = EqAxis.hzToFraction(highHz) * size.width
    if (right <= left) return
    drawRect(
        color = palette.selection.copy(alpha = SHADE_ALPHA),
        topLeft = Offset(left, 0f),
        size = Size(right - left, size.height),
    )
}

/** One numbered dot. Bigger while selected, exactly as the desktop's two sizes are. */
private fun DrawScope.drawHandle(
    index: Int,
    point: EqPoint,
    y: Float,
    color: Color,
    selected: Boolean,
    palette: DesktopPalette,
    measurer: TextMeasurer,
) {
    val diameter = (if (selected) DesktopSizes.eqHandleSizeSelected else DesktopSizes.eqHandleSize).toPx()
    val centre = Offset(EqAxis.hzToFraction(point.frequencyHz) * size.width, y * size.height)
    val fill = if (point.enabled) color else color.copy(alpha = DISABLED_ALPHA)
    drawCircle(color = fill, radius = diameter / 2f, center = centre)
    if (selected) {
        drawCircle(
            color = palette.text,
            radius = diameter / 2f,
            center = centre,
            style = Stroke(width = Dimens.hairline.toPx() * 2),
        )
    }
    val number = index + 1
    val fontSize = if (number >= TWO_DIGITS) {
        DesktopSizes.eqHandleFontSizeSmall.value.sp
    } else {
        DesktopSizes.eqHandleFontSize.value.sp
    }
    val text = measurer.measure("$number", TextStyle(color = palette.accentText, fontSize = fontSize))
    drawText(
        textLayoutResult = text,
        topLeft = Offset(centre.x - text.size.width / 2f, centre.y - text.size.height / 2f),
    )
}

/** A point number at or above this needs the smaller font to fit (11, 12). */
private const val TWO_DIGITS = 11

private const val GRID_ALPHA = 0.35f
private const val FILL_ALPHA = 0.14f
private const val SHADE_ALPHA = 0.3f
private const val DISABLED_ALPHA = 0.3f
private val CURVE_STROKE = 2.dp
private val LABEL_GAP = 4.dp
private val LABEL_SP = 11.sp

