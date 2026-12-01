package com.vanwaaij.dunlin.ui.motion

import androidx.compose.animation.core.Animatable
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import kotlinx.coroutines.delay

/**
 * The first screenful of a list arriving: each of the first [Motion.Stagger.ROWS] rows fades
 * and slides up, [Motion.Stagger.STEP_MS] after the one above it, and the last of them is
 * done inside [Motion.Stagger.TOTAL_MS].
 *
 * **[enabled] is what makes this bearable.** A stagger that runs whenever a row composes
 * runs again every time the list is scrolled back to the top, which is the single most
 * common way this effect is made annoying; the caller passes `false` once the first load
 * has been and gone (see `TrackList`), and rows past the first screenful never animate at
 * all — a hundred-row list must not become a hundred-row animation.
 *
 * The progress is read inside `graphicsLayer` only, so a row arriving does not recompose
 * the row, and nothing recomposes the list.
 */
@Composable
fun Modifier.staggeredEntrance(index: Int, enabled: Boolean): Modifier {
    val reduce = LocalReduceMotion.current
    if (!enabled || reduce || index >= Motion.Stagger.ROWS) return this
    val progress = remember { Animatable(0f) }
    LaunchedEffect(Unit) {
        delay(index.toLong() * Motion.Stagger.STEP_MS)
        progress.animateTo(1f, Motion.Tween.stagger)
    }
    return this.graphicsLayer {
        val value = progress.value
        alpha = value
        translationY = size.height * Motion.Stagger.SLIDE_FRACTION * (1f - value)
    }
}
