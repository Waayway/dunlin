package com.vanwaaij.dunlin.ui.theme

import androidx.compose.material3.Typography
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight

/**
 * Every text style in the app, derived from the desktop's own type (see [DesktopType] for
 * what the desktop actually asks for and where that was read).
 *
 * | Material role | desktop step | weight | what it sets on a phone |
 * |---|---|---|---|
 * | `displayLarge/Medium/Small` | `lyrics` 24/39 | 400 | lyric lines, the one thing the desktop sizes by hand |
 * | `headlineLarge/Medium` | `xl` 20/28 | 700 | a screen's own heading |
 * | `headlineSmall`, `titleLarge` | `lg` 18/28 | 700 | section and shelf headings |
 * | `titleMedium`, `bodyLarge` | `md` 16/24 | 400 | **the body of the app**: the size every Dunlin desktop view renders at |
 * | `titleSmall`, `bodyMedium`, `labelLarge` | `sm` 14/20 | 400 | second lines, buttons |
 * | `bodySmall`, `labelMedium`, `labelSmall` | `xs` 12/16 | 400 | the muted metadata line, pills, badges |
 *
 * Two weights only, the two the desktop has. Material's defaults put `Medium` (500) on half
 * of these roles, which is a third weight the desktop never asks for — so every style is
 * written out here rather than copied from `Typography()` and patched.
 */
internal val DunlinTypography = Typography(
    displayLarge = style(DesktopType.lyrics),
    displayMedium = style(DesktopType.lyrics),
    displaySmall = style(DesktopType.lyrics),
    headlineLarge = style(DesktopType.xl, DesktopType.bold),
    headlineMedium = style(DesktopType.xl, DesktopType.bold),
    headlineSmall = style(DesktopType.lg, DesktopType.bold),
    titleLarge = style(DesktopType.lg, DesktopType.bold),
    titleMedium = style(DesktopType.md),
    titleSmall = style(DesktopType.sm),
    bodyLarge = style(DesktopType.md),
    bodyMedium = style(DesktopType.sm),
    bodySmall = style(DesktopType.xs),
    labelLarge = style(DesktopType.sm),
    labelMedium = style(DesktopType.xs),
    labelSmall = style(DesktopType.xs),
)

// Material 3 carries a second half to its scale — the fifteen `*Emphasized` roles — that
// this app cannot set: the `Typography` constructor that takes them is `internal` in
// material3 (the compiler says so, which is the only reason this comment is here rather
// than an sixteenth-to-thirtieth argument above). Nothing this app draws uses them: they
// belong to Material's expressive components (button groups, floating toolbars), none of
// which appear in any screen. `TypographyTest` therefore checks the fifteen that are ours,
// and docs/theme-parity.md lists this as a known gap rather than a solved problem.

private fun style(
    step: DesktopType.Step,
    weight: FontWeight = DesktopType.regular,
) = TextStyle(
    fontFamily = DesktopType.family,
    fontWeight = weight,
    fontSize = step.size,
    lineHeight = step.lineHeight,
)
