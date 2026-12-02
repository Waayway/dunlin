package com.vanwaaij.dunlin.ui.theme

import androidx.compose.ui.graphics.Color

/**
 * The eight handle colours of the desktop equalizer graph, in order
 * (`crates/app-ui/src/theme.rs`'s `eq_point_colors`). Point *n* uses colour `n % 8`, the
 * same rule `curve.rs` applies, so point 3 is the same colour in both apps.
 *
 * Not part of [DesktopPalette]: that type is the fourteen single-colour tokens, one field
 * per `rgb(...)` line of `Theme::dark()`, and `DesktopTokenParityTest` asserts its field
 * set *is* that list. An eight-entry array is a different shape, so it gets its own file
 * and its own parity test.
 */
object DesktopEqPointColors {
    val Dark: List<Color> = listOf(
        Color(0xFF3BA7E0),
        Color(0xFFE0953B),
        Color(0xFF4CC274),
        Color(0xFFE05FA8),
        Color(0xFFD8CF3F),
        Color(0xFFA478E8),
        Color(0xFF3BE0C4),
        Color(0xFFE0594F),
    )

    val Light: List<Color> = listOf(
        Color(0xFF0F6FA3),
        Color(0xFFB5650A),
        Color(0xFF1F8A4C),
        Color(0xFFB52C80),
        Color(0xFF8A7A00),
        Color(0xFF6C3FC4),
        Color(0xFF0A8C75),
        Color(0xFF9C2B22),
    )

    /** Point `index`'s colour, wrapping as the desktop's `index % len` does. */
    fun of(colors: List<Color>, index: Int): Color = colors[index.mod(colors.size)]
}

/**
 * The handle colours of whichever palette is in force. Keyed off the palette itself rather
 * than off `isSystemInDarkTheme()`, so Settings > Appearance > Light on a dark phone gets
 * the light handles — the same way every other desktop token is resolved
 * ([LocalDesktopPalette]).
 */
val DesktopPalette.eqPointColors: List<Color>
    get() = if (this == DesktopTokens.Light) DesktopEqPointColors.Light else DesktopEqPointColors.Dark
