package com.vanwaaij.dunlin.ui.components

import androidx.compose.animation.core.Animatable
import androidx.compose.foundation.layout.Box
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Pause
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import com.vanwaaij.dunlin.ui.motion.LocalReduceMotion
import com.vanwaaij.dunlin.ui.motion.Motion

/**
 * Play becoming pause, and back: the two glyphs sit on top of each other and swap with a
 * quarter turn and a cross-fade over [Motion.MORPH_MS].
 *
 * A rotate-crossfade rather than a path morph on purpose — Material's play triangle and
 * pause bars have different node counts, so a real path morph would need a hand-drawn
 * intermediate shape in a vector asset, and this reads the same at 24 dp for one `Animatable`.
 *
 * **One leaf, no recomposition.** The morph progress is read only inside the two
 * `graphicsLayer` lambdas, so the button, the row and the player bar around it are
 * untouched while it runs; the only recomposition is the one the `isPlaying` change itself
 * causes.
 *
 * The content description stays on this box (and keeps the wording the instrumented tests
 * and TalkBack already know), because two icons each carrying it would be read out twice.
 */
@Composable
fun PlayPauseIcon(isPlaying: Boolean, modifier: Modifier = Modifier) {
    val progress = remember { Animatable(if (isPlaying) 1f else 0f) }
    val reduce = LocalReduceMotion.current
    LaunchedEffect(isPlaying, reduce) {
        val target = if (isPlaying) 1f else 0f
        if (reduce) progress.snapTo(target) else progress.animateTo(target, Motion.Tween.morph)
    }
    val description = if (isPlaying) "Pause" else "Play"
    Box(modifier.semantics { contentDescription = description }) {
        Icon(
            imageVector = Icons.Filled.PlayArrow,
            contentDescription = null,
            modifier = Modifier.graphicsLayer {
                val shown = 1f - progress.value
                alpha = shown
                rotationZ = -Motion.MORPH_ROTATION_DEG * progress.value
                scaleX = shown
                scaleY = shown
            },
        )
        Icon(
            imageVector = Icons.Filled.Pause,
            contentDescription = null,
            modifier = Modifier.graphicsLayer {
                val shown = progress.value
                alpha = shown
                rotationZ = Motion.MORPH_ROTATION_DEG * (1f - shown)
                scaleX = shown
                scaleY = shown
            },
        )
    }
}
