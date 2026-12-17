package com.vanwaaij.dunlin.ui.theme

import androidx.compose.ui.graphics.Color

/**
 * The eight handle colours of the desktop equalizer graph, in order
 * (`crates/app-ui/src/theme/{dark,light}.rs`'s `eq_point_colors`). Point 1 is the rust
 * accent; the other seven are ordered so no two array-adjacent points (drawn next to each
 * other on the graph, in frequency order) land on hues close enough to be confused. Point
 * *n* uses colour `n % 8`, the same rule `curve.rs` applies, so point 3 is the same colour
 * in both apps.
 *
 * Not part of [DesktopPalette]: that type is the fourteen single-colour tokens, one field
 * per `theme.field = rgb(...)` line of `dark::palette()`, and `DesktopTokenParityTest`
 * asserts its field set *is* that list. An eight-entry array is a different shape, so it
 * gets its own file and its own parity test.
 */
object DesktopEqPointColors {
    val Dark: List<Color> = listOf(
        Color(0xFFE8743B), // 1: accent (rust)
        Color(0xFF3BE0C4), // 2: teal
        Color(0xFFE0953B), // 3: orange
        Color(0xFFA478E8), // 4: purple
        Color(0xFFD8CF3F), // 5: yellow
        Color(0xFFE05FA8), // 6: pink
        Color(0xFFE0594F), // 7: red
        Color(0xFF4CC274), // 8: green
    )

    val Light: List<Color> = listOf(
        Color(0xFFA23D10), // 1: accent (rust)
        Color(0xFF0A8C75), // 2: teal
        Color(0xFFB5650A), // 3: orange
        Color(0xFF6C3FC4), // 4: purple
        Color(0xFF8A7A00), // 5: yellow
        Color(0xFFB52C80), // 6: pink
        Color(0xFF9C2B22), // 7: red
        Color(0xFF1F8A4C), // 8: green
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
