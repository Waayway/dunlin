package com.vanwaaij.dunlin.ui.theme

import androidx.compose.material3.Typography
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight

/**
 * Every text style in the app, derived from the desktop's own eight-step type scale (see
 * [DesktopType] for what the desktop asks for and where that was read).
 *
 * | Material role | desktop step | weight | what it sets on a phone |
 * |---|---|---|---|
 * | `displayLarge`, `displayMedium` | `lyrics` 24/36 | regular / semibold | the lyrics view's other lines / its current line (`LyricsPane.kt`) |
 * | `displaySmall` | `display` 40/44 | bold | the sign-in code (`DeviceCodePanel.kt`) — the phone's own "full-screen, first-run" moment |
 * | `headlineLarge`, `headlineMedium` | `title1` 28/34 | bold | page headings: an album/playlist/artist header, the Now Playing title |
 * | `headlineSmall` | `title3` 18/24 | semibold | card and dialog titles |
 * | `titleLarge` | `title2` 22/28 | bold | section headings (a shelf's title, a search section) |
 * | `titleMedium` | `body` 16/22 | semibold | row and card titles — the README's "row titles 600" |
 * | `titleSmall` | `caption` 13/18 | semibold | a title one notch under `titleMedium` |
 * | `bodyLarge`, `bodyMedium` | `body` 16/22 | regular | **the body of the app**: paragraph and menu text |
 * | `bodySmall` | `caption` 13/18 | regular | the artist line, metadata, helper text |
 * | `labelLarge` | `body` 16/22 | semibold | button and chip text |
 * | `labelMedium`, `labelSmall` | `label` 12/16 | bold | pills and badges (`Badges.kt`) |
 *
 * Three weights only, the three the desktop has. Material's defaults put `Medium` (500) on
 * several of these roles, which is a fourth weight the desktop never asks for — so every
 * style is written out here rather than copied from `Typography()` and patched.
 */
internal val DunlinTypography = Typography(
    displayLarge = style(DesktopType.lyrics, DesktopType.regular),
    displayMedium = style(DesktopType.lyrics, DesktopType.semiBold),
    displaySmall = style(DesktopType.display, DesktopType.bold),
    headlineLarge = style(DesktopType.title1, DesktopType.bold),
    headlineMedium = style(DesktopType.title1, DesktopType.bold),
    headlineSmall = style(DesktopType.title3, DesktopType.semiBold),
    titleLarge = style(DesktopType.title2, DesktopType.bold),
    titleMedium = style(DesktopType.body, DesktopType.semiBold),
    titleSmall = style(DesktopType.caption, DesktopType.semiBold),
    bodyLarge = style(DesktopType.body, DesktopType.regular),
    bodyMedium = style(DesktopType.body, DesktopType.regular),
    bodySmall = style(DesktopType.caption, DesktopType.regular),
    labelLarge = style(DesktopType.body, DesktopType.semiBold),
    labelMedium = style(DesktopType.label, DesktopType.bold),
    labelSmall = style(DesktopType.label, DesktopType.bold),
)

// Material 3 carries a second half to its scale — the fifteen `*Emphasized` roles — that
// this app cannot set: the `Typography` constructor that takes them is `internal` in
// material3 (the compiler says so, which is the only reason this comment is here rather
// than an sixteenth-to-thirtieth argument above). Nothing this app draws uses them: they
// belong to Material's expressive components (button groups, floating toolbars), none of
// which appear in any screen. `TypographyTest` therefore checks the fifteen that are ours,
// and docs/theme-parity.md lists this as a known gap rather than a solved problem.

private fun style(step: DesktopType.Step, weight: FontWeight) = TextStyle(
    fontFamily = DesktopType.family,
    fontWeight = weight,
    fontSize = step.size,
    lineHeight = step.lineHeight,
)
