package com.vanwaaij.dunlin.ui.components

import androidx.compose.animation.animateColorAsState
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import com.vanwaaij.dunlin.ui.motion.LocalReduceMotion
import com.vanwaaij.dunlin.ui.motion.Motion

/**
 * An icon whose tint says whether a mode is on — shuffle, repeat, the sleep timer — and
 * animates between the two colours instead of snapping.
 *
 * `Icon` takes its tint as a parameter, so the animated colour has to be read in
 * composition; that is why this is its own composable and not an inline
 * `animateColorAsState` in `PlayerControls`. The leaf is one `Icon`, so the per-frame
 * recomposition costs one node and stops here — principle 2 in [Motion]'s doc comment
 * allows exactly this shape.
 *
 * Both colours are Material roles (`primary` = the desktop's `accent`,
 * `onSurfaceVariant` = `text_muted`), so nothing here writes a colour.
 */
@Composable
fun ToggleIcon(
    imageVector: ImageVector,
    contentDescription: String?,
    active: Boolean,
    modifier: Modifier = Modifier,
) {
    val scheme = MaterialTheme.colorScheme
    val target = if (active) scheme.primary else scheme.onSurfaceVariant
    val spec = if (LocalReduceMotion.current) {
        Motion.Tween.instantOf<Color>()
    } else {
        Motion.Tween.feedbackOf<Color>()
    }
    val tint by animateColorAsState(targetValue = target, animationSpec = spec, label = "toggleTint")
    Icon(
        imageVector = imageVector,
        contentDescription = contentDescription,
        tint = tint,
        modifier = modifier,
    )
}
