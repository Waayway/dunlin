package com.vanwaaij.dunlin.ui.theme

import androidx.compose.runtime.Immutable
import androidx.compose.ui.graphics.Color

/**
 * One of the desktop shell's two palettes, token for token.
 *
 * The field names are the Rust field names of `Theme` in `crates/app-ui/src/theme.rs`'s
 * struct (the colour fields, in the same order `theme/dark.rs`/`theme/light.rs` assign
 * them), so the two files can be read side by side and `DesktopTokenParityTest` can match
 * them up by name. Nothing is
 * renamed to a Material word here: the translation to Material's colour roles happens
 * once, in [DunlinColorSchemes], where it can be read as a table.
 */
@Immutable
data class DesktopPalette(
    val background: Color,
    val surface: Color,
    val surfaceHover: Color,
    val surfaceActive: Color,
    val border: Color,
    val borderFocus: Color,
    val text: Color,
    val textMuted: Color,
    val accent: Color,
    val accentText: Color,
    val selection: Color,
    val danger: Color,
    val aiBadgeBg: Color,
    val aiBadgeText: Color,
)
