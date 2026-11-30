package com.vanwaaij.dunlin.ui.theme

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider

/** Which scheme the app uses; "System" follows the device setting. */
enum class ThemeChoice { System, Dark, Light }

private val DarkScheme = darkColorScheme(
    primary = Palette.Accent,
    onPrimary = Palette.OnAccent,
    primaryContainer = Palette.AccentContainerDark,
    onPrimaryContainer = Palette.Accent,
    secondary = Palette.AccentDim,
    onSecondary = Palette.OnAccent,
    background = Palette.DarkBackground,
    onBackground = Palette.DarkOnSurface,
    surface = Palette.DarkSurface,
    onSurface = Palette.DarkOnSurface,
    surfaceVariant = Palette.DarkSurfaceHigh,
    onSurfaceVariant = Palette.DarkOnSurfaceVariant,
    surfaceContainer = Palette.DarkSurfaceHigh,
    surfaceContainerHigh = Palette.DarkSurfaceHigh,
    surfaceContainerHighest = Palette.DarkSurfaceHighest,
    outline = Palette.DarkOutline,
    outlineVariant = Palette.DarkSurfaceHighest,
    error = Palette.ErrorDark,
    onError = Palette.OnAccent,
)

private val LightScheme = lightColorScheme(
    primary = Palette.AccentDim,
    onPrimary = Palette.LightSurface,
    primaryContainer = Palette.AccentContainerLight,
    onPrimaryContainer = Palette.OnAccent,
    secondary = Palette.AccentDim,
    onSecondary = Palette.LightSurface,
    background = Palette.LightBackground,
    onBackground = Palette.LightOnSurface,
    surface = Palette.LightSurface,
    onSurface = Palette.LightOnSurface,
    surfaceVariant = Palette.LightSurfaceHigh,
    onSurfaceVariant = Palette.LightOnSurfaceVariant,
    surfaceContainer = Palette.LightSurfaceHigh,
    surfaceContainerHigh = Palette.LightSurfaceHigh,
    surfaceContainerHighest = Palette.LightSurfaceHighest,
    outline = Palette.LightOutline,
    outlineVariant = Palette.LightSurfaceHighest,
    error = Palette.ErrorLight,
    onError = Palette.LightSurface,
)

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
        LocalDunlinColors provides if (dark) DarkDunlinColors else LightDunlinColors,
    ) {
        MaterialTheme(
            colorScheme = if (dark) DarkScheme else LightScheme,
            typography = DunlinTypography,
            shapes = DunlinShapes,
            content = content,
        )
    }
}
