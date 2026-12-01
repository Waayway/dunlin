package com.vanwaaij.dunlin.ui.components

import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.material3.IconButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import com.vanwaaij.dunlin.ui.motion.Motion
import com.vanwaaij.dunlin.ui.motion.pressScale

/**
 * `IconButton` with the app's press spring on it: the same 0.94-and-back as a row or a
 * card, so every tappable thing in the app answers a finger the same way.
 *
 * It exists because the scale needs the button's *own* `InteractionSource` — the press has
 * to come from the button's click handling, not from a second gesture detector competing
 * with it — and threading one through five call sites by hand is how they drift apart.
 * Ripple, semantics and the 48 dp touch target are Material's, untouched.
 */
@Composable
fun PressableIconButton(
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    pressedScale: Float = Motion.Scale.PRESS,
    content: @Composable () -> Unit,
) {
    val interaction = remember { MutableInteractionSource() }
    IconButton(
        onClick = onClick,
        enabled = enabled,
        interactionSource = interaction,
        modifier = modifier.pressScale(interaction, pressedScale),
        content = content,
    )
}
