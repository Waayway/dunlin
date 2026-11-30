package com.vanwaaij.dunlin.ui.theme

import androidx.compose.ui.graphics.Color

/**
 * The only place raw colours are written. Screens and components must read them from
 * `MaterialTheme.colorScheme` or [DunlinColors]; no literal colour anywhere else.
 *
 * Calm and close to the desktop look: near-black layered surfaces and one accent, a
 * muted shorebird blue-grey. Deliberately not TIDAL's cyan.
 */
internal object Palette {
    // Accent (one colour, used for the play button, the active nav item and sliders).
    val Accent = Color(0xFF8FB8C8)
    val AccentDim = Color(0xFF5F8FA0)
    val OnAccent = Color(0xFF0B1418)
    val AccentContainerDark = Color(0xFF263A42)
    val AccentContainerLight = Color(0xFFD3E6EE)

    // Dark scheme surfaces, lightest-on-top layering like the desktop player bar.
    val DarkBackground = Color(0xFF0E0F12)
    val DarkSurface = Color(0xFF121316)
    val DarkSurfaceHigh = Color(0xFF1B1D21)
    val DarkSurfaceHighest = Color(0xFF24272C)
    val DarkOutline = Color(0xFF3A3E45)
    val DarkOnSurface = Color(0xFFE6E8EB)
    val DarkOnSurfaceVariant = Color(0xFF9DA3AC)

    // Light scheme, same hues with the lightness inverted.
    val LightBackground = Color(0xFFFBFBFC)
    val LightSurface = Color(0xFFFFFFFF)
    val LightSurfaceHigh = Color(0xFFF1F3F5)
    val LightSurfaceHighest = Color(0xFFE6E9EC)
    val LightOutline = Color(0xFFC3C8CE)
    val LightOnSurface = Color(0xFF15171A)
    val LightOnSurfaceVariant = Color(0xFF5A6068)

    // Semantic extras that Material 3 has no slot for.
    val ErrorDark = Color(0xFFE59A94)
    val ErrorLight = Color(0xFF8C2F28)
    val AiBadge = Color(0xFFB08A5E)
    val ExplicitBadge = Color(0xFF8A8F97)
    val QualityHiRes = Color(0xFFC9A96B)
}
