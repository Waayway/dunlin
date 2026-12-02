package com.vanwaaij.dunlin.ui.theme

import androidx.compose.ui.unit.dp

/**
 * The desktop shell's size tokens, copied from the same `Theme` as [DesktopTokens]
 * (`crates/app-ui/src/theme.rs`, the `px(...)` block of `Theme::dark()`, theme.rs:160-206;
 * `Theme::light()` repeats the identical numbers at theme.rs:228-274, which
 * `DesktopTokenParityTest` also checks).
 *
 * **gpui `px` maps to Compose `dp` one for one.** Both are logical units that the platform
 * multiplies by the display scale, so a 48 px desktop row and a 48 dp phone row are the
 * same physical size on screens of the same density. There is no conversion factor to get
 * wrong, which is why these are the numbers and not a rescaling of them.
 *
 * Only the tokens a phone has a use for are here. Deliberately absent, because the thing
 * they size does not exist on a phone: `sidebar_width`, `palette_width`,
 * `palette_list_height`, `palette_top_gap` (no command palette), `lyrics_edge_pad`,
 * `volume_slider_width*`, `volume_readout_width`, `eq_band_label_width`,
 * `eq_band_value_width`, `shortcut_chord_width` (no pointer-driven equalizer, volume rail
 * or keyboard-chord list), the three `player_bar_breakpoint_*` window widths (Android uses
 * Material's own width classes, `ui/nav/WidthClass.kt`) and `now_playing_chrome_reserve`.
 * `apps/android/docs/theme-parity.md` lists them with the same reasons.
 */
object DesktopSizes {
    val playerBarHeight = 84.dp
    val playerBarSeekRowHeight = 20.dp
    val playerBarControlsRowHeight = 64.dp
    val coverSize = 160.dp
    val rowHeight = 48.dp
    val listHeadingHeight = 28.dp
    val radius = 8.dp
    val radiusSmall = 4.dp
    val gap = 12.dp
    val gapSmall = 6.dp
    val padding = 16.dp
    val rowNumberWidth = 32.dp
    val smallCoverSize = 28.dp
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
     * The lyric line's own, much larger type size and the gap between two lines
     * (theme.rs:180-181). A size rather than a `TextUnit` because theme.rs states it in
     * `px`; [DunlinTypography] is where it becomes `sp`.
     */
    val lyricsText = 24.dp
    val lyricsLineGap = 14.dp

    /**
     * The equalizer graph and its handles (theme.rs:212-218). The phone draws the same
     * graph the desktop page does, so these are the desktop's own numbers — except that a
     * finger needs a bigger target than a 14 px dot, which is why [Dimens.eqHandleTouch]
     * exists beside [eqHandleSize] rather than replacing it: the dot stays the desktop's
     * size and the *gesture* area around it is the phone's.
     */
    val eqGraphHeight = 220.dp
    val eqHandleSize = 14.dp
    val eqHandleSizeSelected = 18.dp
    val eqFieldValueWidth = 72.dp
    val eqFieldSliderWidth = 200.dp
    val eqHandleFontSize = 11.dp
    val eqHandleFontSizeSmall = 9.dp
}
