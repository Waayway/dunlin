package com.vanwaaij.dunlin.ui.theme

import androidx.compose.ui.unit.dp

/**
 * The desktop shell's size tokens, copied from the same `Theme` as [DesktopTokens]
 * (`crates/app-ui/src/theme/sizes.rs`'s `base()`, the one `px(...)` block shared by both
 * palettes — phase 20a split it out of the old `theme.rs`; see
 * `docs/design/implementation-20a.md`).
 *
 * **gpui `px` maps to Compose `dp` one for one.** Both are logical units that the platform
 * multiplies by the display scale, so a 56 px desktop row and a 56 dp phone row are the
 * same physical size on screens of the same density. There is no conversion factor to get
 * wrong, which is why these are the numbers and not a rescaling of them.
 *
 * Only the tokens a phone has a use for are here. Deliberately absent, because the thing
 * they size does not exist on a phone: `sidebar_width`, `palette_width`,
 * `palette_list_height`, `palette_top_gap` (no command palette), `lyrics_edge_pad`,
 * `volume_slider_width*`, `volume_readout_width`, `shortcut_chord_width` (no pointer-driven
 * equalizer, volume rail or keyboard-chord list), the three `player_bar_breakpoint_*`
 * window widths (Android uses Material's own width classes, `ui/nav/WidthClass.kt`),
 * `now_playing_chrome_reserve`, `row_number_extra_char_width` (no row-number column at
 * all) and `page_padding` (a phone screen has one outer-margin token, [padding], not the
 * desktop's two-tier page/card split). `lyrics_text` is gone from this list entirely, not
 * exempted: phase 20a moved the lyric size off `theme.rs`' `px(...)` block and onto the
 * type scale ([DesktopType.lyrics]), so it is no longer a *size* token to mirror here.
 * `apps/android/docs/theme-parity.md` lists all of these with the same reasons.
 */
object DesktopSizes {
    val playerBarHeight = 84.dp
    val playerBarSeekRowHeight = 20.dp
    val playerBarControlsRowHeight = 64.dp
    val coverSize = 160.dp
    val rowHeight = 56.dp
    val listHeadingHeight = 28.dp
    val radius = 8.dp
    val radiusSmall = 4.dp

    /** Cards and menus (phase 20a; `theme/sizes.rs`' `radius_md`). */
    val radiusMd = 12.dp

    /** Sheets and dialogs (phase 20a; `theme/sizes.rs`' `radius_lg`). */
    val radiusLg = 16.dp
    val gap = 12.dp
    val gapSmall = 8.dp
    val padding = 16.dp
    val rowNumberWidth = 32.dp
    val smallCoverSize = 32.dp
    val fieldWidth = 360.dp

    val iconSize = 16.dp
    val iconSizeLarge = 20.dp
    val playButtonSize = 40.dp
    val iconButtonSize = 32.dp
    val rowIconButtonWidth = 28.dp
    val railHeight = 4.dp
    val railHeightHover = 6.dp
    val rowFavoriteWidth = 28.dp
    val rowQualityWidth = 64.dp
    val rowDurationWidth = 48.dp

    val nowPlayingCoverMax = 560.dp

    /**
     * The gap between two lyric lines, on top of the line's own fixed line height
     * (`sizes.rs`' `lyrics_line_gap`; the line height itself is now
     * [DesktopType.lyrics]).
     */
    val lyricsLineGap = 14.dp

    /**
     * The equalizer graph and its handles (`sizes.rs`' equalizer fields). The phone draws
     * the same graph the desktop page does, so these are the desktop's own numbers —
     * except that a finger needs a bigger target than a 14 px dot, which is why
     * `EqGraph.kt` hit-tests a [Dimens.touchTarget] (48 dp) radius around a handle rather
     * than its own: the dot stays the desktop's size and the *gesture* area around it is
     * the phone's.
     */
    val eqGraphHeight = 220.dp
    val eqHandleSize = 14.dp
    val eqHandleSizeSelected = 18.dp
    val eqFieldValueWidth = 72.dp
    val eqFieldSliderWidth = 200.dp
    val eqHandleFontSize = 11.dp
    val eqHandleFontSizeSmall = 9.dp
}
