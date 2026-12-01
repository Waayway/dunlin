package com.vanwaaij.dunlin.ui.components

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.tween
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.State
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.translate
import com.vanwaaij.dunlin.ui.motion.Motion
import com.vanwaaij.dunlin.ui.motion.ambientMotionAllowed

/**
 * One shimmer for a whole screenful of skeletons.
 *
 * **One** is the point: the sweep is driven by a single `Animatable` created once per
 * skeleton screen and handed to every bar on it, so twenty placeholder rows cost one
 * animation and sweep together instead of twenty that drift apart. The progress is read
 * only inside [shimmer]'s draw lambda, so nothing recomposes while it runs, and the brush
 * itself is built in `drawWithCache` — once per size change, not once per frame.
 *
 * It is an ambient loop, so it stops dead when "Reduce motion" is on, when the system
 * animator scale is 0, and when the app is not resumed ([ambientMotionAllowed]); when it is
 * stopped the bars are still drawn, just flat, which is what a skeleton should look like
 * on a phone that has asked for no motion.
 */
@Stable
class Shimmer internal constructor(
    internal val progress: State<Float>,
    internal val base: Color,
    internal val highlight: Color,
)

@Composable
fun rememberShimmer(): Shimmer {
    val scheme = MaterialTheme.colorScheme
    // The skeleton is the desktop's `surface_active` with its `surface_hover` sweeping
    // across it, by way of the two Material roles 9j maps them to. No colour of our own.
    val base = scheme.surfaceVariant
    val highlight = scheme.surfaceContainerHighest
    val progress = remember { Animatable(0f) }
    val allowed = ambientMotionAllowed()
    LaunchedEffect(allowed) {
        if (!allowed) {
            progress.snapTo(0f)
            return@LaunchedEffect
        }
        val spec = tween<Float>(Motion.Loop.SHIMMER_MS, easing = LinearEasing)
        while (true) {
            progress.snapTo(0f)
            progress.animateTo(1f, spec)
        }
    }
    return remember(progress, base, highlight) { Shimmer(progress.asState(), base, highlight) }
}

/**
 * Paint this box as a piece of a skeleton: the flat base colour with the shared highlight
 * sweeping across it.
 *
 * Give it a shape with `Modifier.clip` before this, exactly as a real row's cover or a text
 * bar is shaped — a skeleton is only useful if it is the shape of the thing it stands in for.
 */
fun Modifier.shimmer(shimmer: Shimmer): Modifier = this.drawWithCache {
    val sweep = size.width * SWEEP_WIDTH
    val brush = Brush.linearGradient(
        colors = listOf(shimmer.base, shimmer.highlight, shimmer.base),
        start = Offset.Zero,
        end = Offset(sweep, 0f),
    )
    onDrawBehind {
        drawRect(shimmer.base)
        // One pass from just off the left edge to just off the right one.
        val travel = (size.width + sweep) * shimmer.progress.value - sweep
        translate(left = travel) {
            drawRect(brush = brush, topLeft = Offset.Zero, size = size.copy(width = sweep))
        }
    }
}

/** How wide the moving highlight is, as a fraction of the bar it crosses. */
private const val SWEEP_WIDTH = 0.6f
