package com.vanwaaij.dunlin.ui.theme

import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Shapes

/**
 * Material's five shape tiers over the desktop's two radii: `radius_small` (4) for a pill
 * or a badge, `radius` (8) for everything that is a surface — a card, a cover, a dialog, a
 * sheet, the player bar.
 *
 * The ladder really does collapse: the desktop has no third radius, so giving Material's
 * `large` or `extraLarge` one would round a bottom sheet more than the dialog it replaces.
 * `extraSmall` is the only tier that differs, and it is the one the badges use.
 */
internal val DunlinShapes = Shapes(
    extraSmall = RoundedCornerShape(DesktopSizes.radiusSmall),
    small = RoundedCornerShape(DesktopSizes.radius),
    medium = RoundedCornerShape(DesktopSizes.radius),
    large = RoundedCornerShape(DesktopSizes.radius),
    extraLarge = RoundedCornerShape(DesktopSizes.radius),
)
