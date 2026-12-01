package com.vanwaaij.dunlin.ui.theme

import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.sp

/**
 * What the desktop actually asks for, in type. This is the evidence behind
 * [DunlinTypography], so the translation can be argued with rather than trusted.
 *
 * **There is no font file.** `crates/app-ui` never sets a family, and neither
 * `gpui-kit-0.11.0` nor `gpui-kit-assets-0.11.0` (whose `assets/` holds only Lucide SVG
 * icons) nor `gpui-component-0.11.0` nor `gpui-base-0.11.0` carries a `.ttf` or `.otf`.
 * The family comes from `gpui-component`'s theme default, `".SystemUIFont"`
 * (`theme/mod.rs:796`, repeated as `TypographyTokens::default().sans` in
 * `gpui-base/src/theme_tokens.rs:191`) — gpui's name for *the platform's own UI font*,
 * which is also gpui's `TextStyle::default()` (`gpui-0.2.2/src/style.rs:406`).
 *
 * So the Android counterpart is the device's own sans ([family]), bundling nothing: there
 * is no licence to note and no download to pay for, and a phone set to a different system
 * font follows it exactly as the desktop follows the one in the OS.
 *
 * **The sizes.** `theme.rs` has no type scale — its only type tokens are the lyric size and
 * the gap between lyric lines ([lyrics], from `DesktopSizes.lyricsText`/`lyricsLineGap`).
 * Everything else in the desktop shell renders at the inherited default: gpui's
 * `TextStyle::default()` is `rems(1.)` with the kit's rem size set to `font_size`, which is
 * `px(16.)` (`theme/mod.rs:797`, applied by `root.rs:731`), with gpui's `phi()` line height
 * — `relative(1.618034)` (`geometry.rs:3572`). 16 px at 1.618 is a 25.9 px line, which is
 * why the kit's own `md` token is 16/24 and why [md] is the body of this app.
 *
 * The five steps below are that theme's typography tokens
 * (`gpui-base/src/theme_tokens.rs:193-197`), used by the kit's own widgets; Dunlin's desktop
 * views all sit on [md]. They are what gives the phone a ladder — a screen title has to be
 * able to differ from a row — without inventing a size the desktop stack has not got.
 *
 * **The weights.** Two, because the desktop uses two: the default (400) everywhere, and
 * `FontWeight::BOLD` (700) on the Now Playing title (`pages/now_playing/left.rs:48`) and the
 * current lyric line (`pages/lyrics.rs:264`).
 */
object DesktopType {

    /** The platform's own UI font, the counterpart of gpui's `".SystemUIFont"`. */
    val family: FontFamily = FontFamily.SansSerif

    /** gpui's `phi()`: the line height of every line the desktop does not size itself. */
    const val PHI = 1.618034f

    val regular: FontWeight = FontWeight.Normal
    val bold: FontWeight = FontWeight.Bold

    /** `TypographyTokens::default()`: size to line height, in `sp`. */
    val xs: Step = Step(12.sp, 16.sp)
    val sm: Step = Step(14.sp, 20.sp)
    val md: Step = Step(16.sp, 24.sp)
    val lg: Step = Step(18.sp, 28.sp)
    val xl: Step = Step(20.sp, 28.sp)

    /**
     * The lyric line: `theme.rs`' own 24 px, at gpui's φ line height (the lyrics page sets
     * the size and lets the line height follow), rounded to whole `sp`.
     */
    val lyrics: Step = Step(
        DesktopSizes.lyricsText.value.sp,
        (DesktopSizes.lyricsText.value * PHI).toInt().sp,
    )

    /** One step of the scale: a size and the line height that goes with it. */
    data class Step(val size: TextUnit, val lineHeight: TextUnit)
}
