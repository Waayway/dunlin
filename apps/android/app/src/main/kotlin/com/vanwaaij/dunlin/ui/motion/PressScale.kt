package com.vanwaaij.dunlin.ui.motion

import androidx.compose.animation.core.Animatable
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.interaction.InteractionSource
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.PressInteraction
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import kotlinx.coroutines.launch

/**
 * The press feedback every tappable surface in the app uses: it shrinks a little under the
 * finger and springs back with a light overshoot when the finger lifts.
 *
 * **Nothing here recomposes.** The press is observed in a coroutine, not read in
 * composition, and the scale is read inside the `graphicsLayer` lambda — so a press
 * invalidates one layer and not the row, the card or the list around it. That is principle
 * 2 in [Motion]'s doc comment, and it is why this is a modifier rather than a wrapper
 * composable with `collectIsPressedAsState()` in it.
 *
 * The ripple is untouched: [pressScaleClickable] passes `LocalIndication.current` straight
 * through to `clickable`, and because the layer is applied *outside* it, the ripple scales
 * with the surface instead of sliding against it.
 */
@Composable
fun Modifier.pressScale(
    interaction: InteractionSource,
    pressedScale: Float = Motion.Scale.PRESS,
): Modifier {
    val scale = remember { Animatable(1f) }
    val reduce = LocalReduceMotion.current
    LaunchedEffect(interaction, pressedScale, reduce) {
        // A press can be followed by a second one before the first is released (two
        // fingers, or a stale cancel), so this counts rather than toggles: the surface is
        // down while anything is holding it.
        var held = 0
        interaction.interactions.collect { event ->
            when (event) {
                is PressInteraction.Press -> held++
                is PressInteraction.Release, is PressInteraction.Cancel -> held--
                else -> return@collect
            }
            val down = held > 0
            val target = if (down) pressedScale else 1f
            val spec = when {
                reduce -> Motion.Tween.instant
                down -> Motion.Spring.press
                else -> Motion.Spring.release
            }
            // Launched, so a release that arrives mid-press animation replaces it instead
            // of queueing behind it (Animatable cancels the running animation itself).
            launch { scale.animateTo(target, spec) }
        }
    }
    return this.graphicsLayer {
        val value = scale.value
        scaleX = value
        scaleY = value
    }
}

/**
 * `Modifier.clickable` with [pressScale] on top: the one-line form rows and cards use.
 *
 * Keeps `clickable`'s own ripple ([LocalIndication]) and its semantics, so this is a
 * drop-in replacement for `Modifier.clickable(onClick = …)` and nothing about
 * accessibility or the instrumented tests changes.
 *
 * [onLongClick] is the track row's overflow menu (D-21): null everywhere else, which
 * keeps every other row on the plain `clickable` it always used rather than
 * `combinedClickable`'s slightly different gesture detector.
 */
@OptIn(ExperimentalFoundationApi::class)
@Composable
fun Modifier.pressScaleClickable(
    onClick: () -> Unit,
    pressedScale: Float = Motion.Scale.PRESS,
    enabled: Boolean = true,
    onClickLabel: String? = null,
    onLongClick: (() -> Unit)? = null,
): Modifier {
    val interaction = remember { MutableInteractionSource() }
    val scaled = this.pressScale(interaction, pressedScale)
    return if (onLongClick == null) {
        scaled.clickable(
            interactionSource = interaction,
            indication = LocalIndication.current,
            enabled = enabled,
            onClickLabel = onClickLabel,
            onClick = onClick,
        )
    } else {
        scaled.combinedClickable(
            interactionSource = interaction,
            indication = LocalIndication.current,
            enabled = enabled,
            onClickLabel = onClickLabel,
            onLongClick = onLongClick,
            onClick = onClick,
        )
    }
}
