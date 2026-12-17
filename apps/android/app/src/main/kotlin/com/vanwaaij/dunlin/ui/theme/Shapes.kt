package com.vanwaaij.dunlin.ui.theme

import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Shapes

/**
 * Material's five shape tiers over the desktop's four radii (phase 20a; `theme/sizes.rs`):
 * `radius_small` (4) for a pill or a badge, `radius` (8) for a button, field or cover,
 * `radius_md` (12) for a card or a menu, `radius_lg` (16) for a sheet or a dialog.
 *
 * `large` and `extraLarge` both get `radius_lg`: Material's own defaults reach for
 * `extraLarge` on a `ModalBottomSheet` or `AlertDialog` and for `large` on little else this
 * app draws, so collapsing the two keeps a sheet and a dialog at the one size the desktop
 * gives both rather than inventing a fifth radius it does not have.
 */
internal val DunlinShapes = Shapes(
    extraSmall = RoundedCornerShape(DesktopSizes.radiusSmall),
    small = RoundedCornerShape(DesktopSizes.radius),
    medium = RoundedCornerShape(DesktopSizes.radiusMd),
    large = RoundedCornerShape(DesktopSizes.radiusLg),
    extraLarge = RoundedCornerShape(DesktopSizes.radiusLg),
)
