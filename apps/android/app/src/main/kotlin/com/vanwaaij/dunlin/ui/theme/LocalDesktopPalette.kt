package com.vanwaaij.dunlin.ui.theme

import androidx.compose.runtime.staticCompositionLocalOf

/**
 * The desktop tokens of the palette currently in force, by their desktop names, for the
 * handful of things Material 3 has no colour role for: the AI pill (`ai_badge_bg` /
 * `ai_badge_text`), the neutral "E" and quality pills (`surface_active` / `text_muted`)
 * and anything else that has to be a *named* desktop token rather than a Material role.
 *
 * Everything Material draws itself still comes from `MaterialTheme.colorScheme`
 * ([DunlinColorSchemes]) — this is the escape hatch for the places the roles do not
 * reach, not a second theme. `NoRawColoursTest` is what keeps the choice to those two.
 */
val LocalDesktopPalette = staticCompositionLocalOf { DesktopTokens.Dark }
