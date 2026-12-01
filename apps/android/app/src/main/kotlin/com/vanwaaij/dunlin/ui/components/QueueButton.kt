package com.vanwaaij.dunlin.ui.components

import androidx.compose.animation.core.Animatable
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.QueueMusic
import androidx.compose.material3.Badge
import androidx.compose.material3.BadgedBox
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import com.vanwaaij.dunlin.ui.motion.LocalReduceMotion
import com.vanwaaij.dunlin.ui.motion.Motion

/**
 * The top bar's queue button, with the number of tracks waiting on it.
 *
 * The badge pops when the count changes — the feedback for "that was added to the queue"
 * when the queue itself is not on screen. The pop scale is read inside `graphicsLayer`, so
 * a changed count recomposes this button once (for the new number) and animates without
 * recomposing anything, least of all the top bar it sits in.
 *
 * No badge at all when the queue is empty: a zero is noise.
 */
@Composable
fun QueueButton(count: Int, onClick: () -> Unit, modifier: Modifier = Modifier) {
    val pop = remember { Animatable(1f) }
    val reduce = LocalReduceMotion.current
    val first = remember { arrayOf(true) }
    LaunchedEffect(count, reduce) {
        // Not on the first composition: opening the app with 40 tracks already queued is
        // not news, and every top-level screen change would re-announce it.
        if (first[0]) {
            first[0] = false
            return@LaunchedEffect
        }
        if (reduce || count == 0) return@LaunchedEffect
        pop.animateTo(Motion.Scale.HEART_POP, Motion.Spring.pop)
        pop.animateTo(1f, Motion.Spring.pop)
    }
    BadgedBox(
        modifier = modifier,
        badge = {
            if (count > 0) {
                Badge(
                    modifier = Modifier.graphicsLayer {
                        val value = pop.value
                        scaleX = value
                        scaleY = value
                    },
                ) {
                    Text(count.toString())
                }
            }
        },
    ) {
        IconButton(onClick = onClick) {
            Icon(Icons.Filled.QueueMusic, contentDescription = "Queue")
        }
    }
}
