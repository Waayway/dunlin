package com.vanwaaij.dunlin.ui.theme

import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.sp
import com.vanwaaij.dunlin.R

/**
 * What the desktop actually asks for, in type — the evidence behind [DunlinTypography], so
 * the translation can be argued with rather than trusted.
 *
 * **Manrope, bundled.** Phase 20a gave the desktop one typeface everywhere
 * (`crates/app-ui/src/theme/fonts.rs`'s three weights, `assets/fonts/manrope/`), replacing
 * the earlier "no font file anywhere, so Android follows the platform's own sans" state.
 * [family] loads the same three `.ttf`s the desktop embeds with `include_bytes!`, copied
 * into `app/src/main/res/font/` by the `copyManropeFonts` Gradle task
 * (`app/build.gradle.kts`) rather than checked in twice, so there is one file on disk this
 * repository ships and both platforms read it.
 *
 * **The scale.** `theme/type_scale.rs`'s eight steps (`docs/design/README.md`'s type
 * table), each a fixed size and line height — never the default phi ratio, so a fallback
 * glyph (a script Manrope does not cover) never changes a row's height. [DunlinTypography]
 * maps Material's fifteen roles onto these eight; a role's weight is one of the three the
 * desktop actually draws ([regular], [semiBold], [bold]).
 *
 * **Tabular figures.** Manrope's default digits are proportional; [numeric] turns on the
 * `tnum` OpenType feature the same way the desktop's `TypeScaleExt::numeric()` does, for
 * durations, track numbers, times and counts.
 */
object DesktopType {

    /** The three bundled weights; `copyManropeFonts` is what puts the files in `res/font/`. */
    val family: FontFamily = FontFamily(
        Font(R.font.manrope_regular, FontWeight.Normal),
        Font(R.font.manrope_semibold, FontWeight.SemiBold),
        Font(R.font.manrope_bold, FontWeight.Bold),
    )

    /** The two weights `type_scale.rs` never uses are not here: there is no Light, no Medium. */
    val regular: FontWeight = FontWeight.Normal
    val semiBold: FontWeight = FontWeight.SemiBold
    val bold: FontWeight = FontWeight.Bold

    /** Full-screen Now Playing title, first-run screens. */
    val display: Step = Step(40.sp, 44.sp)

    /** Page headings: album, playlist, artist, collection, settings. */
    val title1: Step = Step(28.sp, 34.sp)

    /** Section headings. */
    val title2: Step = Step(22.sp, 28.sp)

    /** Card and dialog titles. */
    val title3: Step = Step(18.sp, 24.sp)

    /** Track and menu text, settings — the app's one 16 sp body. */
    val body: Step = Step(16.sp, 22.sp)

    /** Artist line, metadata, helper text. */
    val caption: Step = Step(13.sp, 18.sp)

    /** Pills, badges, column heads — sentence case everywhere else; apply `.uppercase()` here. */
    val label: Step = Step(12.sp, 16.sp)

    /** The lyrics view: the current line at [semiBold], every other line at [regular]. */
    val lyrics: Step = Step(24.sp, 36.sp)

    /** One step of the scale: a size and the fixed line height that goes with it. */
    data class Step(val size: TextUnit, val lineHeight: TextUnit)
}

/**
 * Tabular figures on: every digit the same advance width, so "10" and "11" line up with
 * single digits by their last digit instead of their first — the same `tnum` the desktop's
 * `TypeScaleExt::numeric()` turns on. Applied at the call sites that render a duration, a
 * time or a count (`Timeline.kt`'s elapsed/remaining labels, `TrackRow.kt`'s duration
 * column, `EqValueSlider.kt`'s readout).
 */
fun TextStyle.numeric(): TextStyle = copy(fontFeatureSettings = "tnum")
