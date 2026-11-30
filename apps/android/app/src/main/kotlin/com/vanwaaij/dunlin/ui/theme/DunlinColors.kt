package com.vanwaaij.dunlin.ui.theme

import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color

/** Colours the app needs that Material 3's [androidx.compose.material3.ColorScheme] has no slot for. */
@Immutable
data class DunlinColors(
    val aiBadge: Color,
    val explicitBadge: Color,
    val qualityHiRes: Color,
    val rowHighlight: Color,
)

internal val DarkDunlinColors = DunlinColors(
    aiBadge = Palette.AiBadge,
    explicitBadge = Palette.ExplicitBadge,
    qualityHiRes = Palette.QualityHiRes,
    rowHighlight = Palette.DarkSurfaceHighest,
)

internal val LightDunlinColors = DunlinColors(
    aiBadge = Palette.AiBadge,
    explicitBadge = Palette.ExplicitBadge,
    qualityHiRes = Palette.QualityHiRes,
    rowHighlight = Palette.LightSurfaceHighest,
)

val LocalDunlinColors = staticCompositionLocalOf { DarkDunlinColors }
