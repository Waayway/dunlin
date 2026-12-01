package com.vanwaaij.dunlin.ui.player

import androidx.compose.animation.core.animate
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.dp
import com.vanwaaij.dunlin.ui.motion.LocalReduceMotion
import com.vanwaaij.dunlin.ui.motion.Motion
import com.vanwaaij.dunlin.ui.motion.rememberHaptics
import kotlin.math.min

/**
 * Drag the mini player up to open Now Playing.
 *
 * The strip follows the finger (and resists, at [Motion.Sheet.LIFT_RESISTANCE], so a
 * gesture that starts on it does not fly off), the phone ticks once when the drag passes
 * the point where letting go would open it, and the release is decided by [SheetSettle] — a
 * flick opens it however far it got, a slow drag has to cross
 * [Motion.Sheet.OPEN_FRACTION] of the lift.
 *
 * The offset is written to a `FloatState` that is read **only** inside `graphicsLayer`, so
 * dragging the mini player moves one layer and recomposes nothing — not the bottom bar it
 * lives in, not the shell.
 *
 * Tapping still opens it (that is `pressScaleClickable` on the same row), and the route is
 * untouched, so a deep link, the rail's player bar and anything else still reach Now
 * Playing the ordinary way.
 */
@Composable
fun Modifier.miniPlayerDrag(onOpen: () -> Unit): Modifier {
    val density = LocalDensity.current
    val haptics = rememberHaptics()
    val reduce = LocalReduceMotion.current
    val limitPx = with(density) { Motion.Sheet.OPEN_DISTANCE_DP.dp.toPx() }
    val flickPx = with(density) { Motion.Sheet.FLICK_VELOCITY_DP_S.dp.toPx() }
    val lift = remember { mutableFloatStateOf(0f) }
    val armed = remember { booleanArrayOf(false) }

    val state = rememberDraggableState { delta ->
        // Upwards is negative in Compose, and only upwards lifts: pulling down on the mini
        // player is for the content behind it, not for this gesture.
        val next = (lift.floatValue - delta * Motion.Sheet.LIFT_RESISTANCE)
            .coerceIn(0f, limitPx)
        val wasArmed = armed[0]
        armed[0] = next >= limitPx * Motion.Sheet.OPEN_FRACTION
        if (armed[0] && !wasArmed) haptics.threshold()
        lift.floatValue = next
    }

    return this
        .graphicsLayer { translationY = -lift.floatValue }
        .draggable(
            state = state,
            orientation = Orientation.Vertical,
            onDragStopped = { velocity ->
                val opens = SheetSettle.commits(
                    travelled = lift.floatValue,
                    limit = limitPx,
                    // The gesture's velocity is negative upwards; the journey is upwards.
                    velocity = -velocity,
                    fraction = Motion.Sheet.OPEN_FRACTION,
                    flickVelocity = flickPx,
                )
                armed[0] = false
                val from = lift.floatValue
                if (opens) onOpen()
                animate(
                    initialValue = from,
                    targetValue = 0f,
                    animationSpec = if (reduce) Motion.Tween.instant else Motion.Spring.sheet,
                ) { value, _ -> lift.floatValue = value }
            },
        )
}

/**
 * Drag Now Playing down to go back, continuously: the screen follows the finger, dims as it
 * goes, and either springs back or pops the back stack when the finger lifts. The system
 * back button and the predictive-back gesture still do the same thing (phase 9b's
 * `popExitTransition`), so this adds a way rather than replacing one.
 *
 * `translationY` and `alpha` are read in the layer lambda, so a 2000-pixel drag costs no
 * recomposition at all: the cover, the lyrics and the queue pane are untouched while the
 * whole screen moves.
 */
@Composable
fun Modifier.dragDownToDismiss(onDismiss: () -> Unit): Modifier {
    val density = LocalDensity.current
    val haptics = rememberHaptics()
    val reduce = LocalReduceMotion.current
    val flickPx = with(density) { Motion.Sheet.FLICK_VELOCITY_DP_S.dp.toPx() }
    val offset = remember { mutableFloatStateOf(0f) }
    // The screen's own height, learned in the layer lambda rather than from a
    // BoxWithConstraints: this has to be a modifier so that the caller keeps its layout.
    val heightPx = remember { floatArrayOf(0f) }
    val armed = remember { booleanArrayOf(false) }

    val state = rememberDraggableState { delta ->
        val limit = heightPx[0]
        if (limit <= 0f) return@rememberDraggableState
        val next = (offset.floatValue + delta).coerceIn(0f, limit)
        val wasArmed = armed[0]
        armed[0] = next >= limit * Motion.Sheet.DISMISS_FRACTION
        if (armed[0] && !wasArmed) haptics.threshold()
        offset.floatValue = next
    }

    return this
        .graphicsLayer {
            heightPx[0] = size.height
            val travelled = offset.floatValue
            translationY = travelled
            // Dim with the distance, so letting go halfway reads as "this is going away".
            val dimmed = min(1f, travelled / (size.height * Motion.Sheet.DIM_OVER))
            alpha = 1f - dimmed * Motion.Sheet.DIM_MAX
        }
        .draggable(
            state = state,
            orientation = Orientation.Vertical,
            onDragStopped = { velocity ->
                val dismisses = SheetSettle.commits(
                    travelled = offset.floatValue,
                    limit = heightPx[0],
                    velocity = velocity,
                    fraction = Motion.Sheet.DISMISS_FRACTION,
                    flickVelocity = flickPx,
                )
                armed[0] = false
                if (dismisses) {
                    onDismiss()
                    // Straight back to zero: this destination stays composed until its pop
                    // transition has finished, and it must not be left half off screen if
                    // it is navigated to again.
                    offset.floatValue = 0f
                } else {
                    animate(
                        initialValue = offset.floatValue,
                        targetValue = 0f,
                        initialVelocity = velocity,
                        animationSpec = if (reduce) Motion.Tween.instant else Motion.Spring.sheet,
                    ) { value, _ -> offset.floatValue = value }
                }
            },
        )
}
