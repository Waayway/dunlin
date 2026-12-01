package com.vanwaaij.dunlin.ui.theme

import androidx.compose.material3.ColorScheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.ui.graphics.Color

/**
 * The one place the desktop's tokens become Material 3 colour roles.
 *
 * Material stays the component framework — `Card`, `NavigationBar`, `ModalBottomSheet`,
 * `Slider`, `Switch` and `Snackbar` all colour themselves from the scheme — so the whole
 * app follows the desktop by this table alone, and no screen has to know a colour. Every
 * role Material has is named here on purpose: an unnamed role would keep Material's own
 * baseline (a purple), and `ColorSchemeMappingTest` reflects over `ColorScheme` and fails
 * if any role is missing from the table below.
 *
 * | Material role | desktop token | why |
 * |---|---|---|
 * | `primary`, `secondary`, `tertiary`, `inversePrimary` | `accent` | the desktop has exactly one accent (play button, seek fill, active item); Material's three accent slots all get it rather than inventing two more hues |
 * | `onPrimary`, `onSecondary`, `onTertiary`, `onError` | `accent_text` | what the desktop puts on a filled accent |
 * | `primaryContainer` / `onPrimaryContainer` | `selection` / `text` | the desktop's accent-tinted container, contrast-checked by theme.rs' own tests |
 * | `secondaryContainer`, `tertiaryContainer` / their `on…` | `surface_active` / `text` | the selected row: `sidebar.rs:289` fills with `surface_active` and brightens the label to `text`, which is what a selected `NavigationBarItem` or `FilterChip` draws |
 * | `background` / `onBackground` | `background` / `text` | the page. `Scaffold` fills with this, `app.rs` fills the window with it |
 * | `surface` / `onSurface` | `surface` / `text` | chrome and cards: the desktop's sidebar, player bar, dialogs, settings cards and command palette all use `surface` |
 * | `surfaceVariant` / `onSurfaceVariant` | `surface_hover` / `text_muted` | the one step above a card, and the muted text that labels most of this app |
 * | every `surfaceContainer*`, `surfaceBright` | `surface` | Material's elevation ladder collapses to one colour, because the desktop has one card colour; its `surface_hover`/`surface_active` are interaction states, not tiers |
 * | `surfaceDim` | `background` | the dimmest surface is the page |
 * | `surfaceTint` | `surface` | tinting a surface with itself is what makes elevation never shift a colour, which is the desktop's flat, border-drawn look |
 * | `inverseSurface` / `inverseOnSurface` | `surface` / `text` | a `Snackbar` is a card, not an inverted one: the desktop's toast is `popover` (= `surface`) with ordinary text (`notification.rs:432`) |
 * | `error` / `errorContainer` / `onErrorContainer` | `danger` / `surface_active` / `danger` | the desktop never *fills* with danger — it colours text and icons with it (`pages/login.rs:203`) |
 * | `outline`, `outlineVariant` | `border` | one border token; dividers and outlines are the same line on the desktop |
 * | `scrim` | the **dark** palette's `background` | the veil behind a sheet is dark in both themes, as the kit's own modal layer is; a light-grey veil would read as fog |
 * | the `*Fixed*` family | `selection` / `text` / `accent` / `text_muted` | no Material component draws these; they are mapped so nothing can fall through to a baseline purple |
 */
/**
 * The veil Material draws (at its own 32% alpha) behind a modal sheet or dialog. The dark
 * palette's `background` in **both** schemes: what is behind the sheet has to recede, and
 * dimming a light page with a light grey does not do that.
 *
 * Declared before the two schemes because a top-level `val` is initialised in source
 * order, and a scheme built before this one is assigned would carry a transparent scrim.
 */
internal val SCRIM: Color = DesktopTokens.Dark.background

internal val DarkColorScheme: ColorScheme = schemeOf(DesktopTokens.Dark)

internal val LightColorScheme: ColorScheme = schemeOf(DesktopTokens.Light)

/**
 * The table above, as code. `darkColorScheme` is the factory for both schemes: with every
 * role named, the factory only decides what an *unnamed* role would be, and the mapping
 * test is what guarantees there is no unnamed role.
 */
private fun schemeOf(palette: DesktopPalette): ColorScheme = with(palette) {
    darkColorScheme(
        primary = accent,
        onPrimary = accentText,
        primaryContainer = selection,
        onPrimaryContainer = text,
        inversePrimary = accent,
        secondary = accent,
        onSecondary = accentText,
        secondaryContainer = surfaceActive,
        onSecondaryContainer = text,
        tertiary = accent,
        onTertiary = accentText,
        tertiaryContainer = surfaceActive,
        onTertiaryContainer = text,
        background = background,
        onBackground = text,
        surface = surface,
        onSurface = text,
        surfaceVariant = surfaceHover,
        onSurfaceVariant = textMuted,
        surfaceTint = surface,
        inverseSurface = surface,
        inverseOnSurface = text,
        error = danger,
        onError = accentText,
        errorContainer = surfaceActive,
        onErrorContainer = danger,
        outline = border,
        outlineVariant = border,
        scrim = SCRIM,
        surfaceBright = surface,
        surfaceDim = background,
        surfaceContainer = surface,
        surfaceContainerHigh = surface,
        surfaceContainerHighest = surface,
        surfaceContainerLow = surface,
        surfaceContainerLowest = surface,
        primaryFixed = selection,
        primaryFixedDim = accent,
        onPrimaryFixed = text,
        onPrimaryFixedVariant = textMuted,
        secondaryFixed = selection,
        secondaryFixedDim = accent,
        onSecondaryFixed = text,
        onSecondaryFixedVariant = textMuted,
        tertiaryFixed = selection,
        tertiaryFixedDim = accent,
        onTertiaryFixed = text,
        onTertiaryFixedVariant = textMuted,
    )
}
