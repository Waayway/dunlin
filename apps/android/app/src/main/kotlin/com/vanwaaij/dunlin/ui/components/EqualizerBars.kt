package com.vanwaaij.dunlin.ui.components

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.tween
import androidx.compose.foundation.layout.Box
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import com.vanwaaij.dunlin.ui.motion.Motion
import com.vanwaaij.dunlin.ui.motion.ambientMotionAllowed
import com.vanwaaij.dunlin.ui.player.LocalIsPlaying
import kotlin.math.PI
import kotlin.math.sin

/**
 * Three bars bouncing on the row that is playing — the one thing in a list of forty tracks
 * that says "this one" without a word.
 *
 * **It costs one `Animatable` and no recomposition.** The three heights are a sine of one
 * 0..1 phase, each a third of a cycle apart, computed and drawn inside `drawBehind`; the
 * phase is never read in composition. It stops — not slows, stops — when playback pauses,
 * when "Reduce motion" is on, when the system animator scale is 0, when the app is not
 * resumed ([ambientMotionAllowed]), and when the row scrolls off screen, which needs no
 * code because a `LazyColumn` disposes the row and the coroutine with it.
 *
 * Stopped, it draws the three bars at rest, so the marker stays and only the motion goes.
 */
@Composable
fun EqualizerBars(modifier: Modifier = Modifier) {
    val playing by LocalIsPlaying.current
    val allowed = ambientMotionAllowed()
    val phase = remember { Animatable(0f) }
    val running = playing && allowed
    LaunchedEffect(running) {
        if (!running) {
            phase.snapTo(0f)
            return@LaunchedEffect
        }
        val spec = tween<Float>(Motion.Loop.EQUALIZER_MS, easing = LinearEasing)
        while (true) {
            phase.snapTo(0f)
            phase.animateTo(1f, spec)
        }
    }
    val color = MaterialTheme.colorScheme.primary
    Box(
        modifier.drawBehind {
            val gap = size.width / (BARS * 2f - 1f)
            val width = gap
            for (bar in 0 until BARS) {
                val offset = phase.value + bar.toFloat() / BARS
                // sin() in 0..1, so a bar is never shorter than REST and never taller than 1.
                val wave = (sin(offset * 2f * PI.toFloat()) + 1f) / 2f
                val height = size.height * (REST + (1f - REST) * wave)
                drawRect(
                    color = color,
                    topLeft = Offset(x = bar * gap * 2f, y = size.height - height),
                    size = Size(width = width, height = height),
                )
            }
        },
    )
}

/** Three, because two is a stutter and four is a visualiser. */
private const val BARS = 3

/** How tall a bar is at the bottom of its bounce, and when stopped. */
private const val REST = 0.25f
