package com.vanwaaij.dunlin.ui.theme

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider

/** Which scheme the app uses; "System" follows the device setting. */
enum class ThemeChoice { System, Dark, Light }

/**
 * The app's theme: the desktop's tokens, as Material 3's colour roles, type and shapes.
 *
 * **No dynamic colour.** Material's wallpaper-derived palette is deliberately not offered:
 * the owner wants Dunlin to look like Dunlin on the desktop, and a scheme taken from the
 * phone's wallpaper is by definition a different product every time the wallpaper changes.
 *
 * `System` follows the device's light/dark setting, which is what the desktop does with
 * `ThemeChoice::System` and `WindowAppearance` (`theme.rs:289`, `Theme::for_choice`); the
 * two overrides are the same two the desktop's settings page offers.
 */
@Composable
fun DunlinTheme(
    choice: ThemeChoice = ThemeChoice.System,
    content: @Composable () -> Unit,
) {
    val dark = when (choice) {
        ThemeChoice.System -> isSystemInDarkTheme()
        ThemeChoice.Dark -> true
        ThemeChoice.Light -> false
    }
    CompositionLocalProvider(
        LocalDesktopPalette provides if (dark) DesktopTokens.Dark else DesktopTokens.Light,
    ) {
        MaterialTheme(
            colorScheme = if (dark) DarkColorScheme else LightColorScheme,
            typography = DunlinTypography,
            shapes = DunlinShapes,
            content = content,
        )
    }
}
