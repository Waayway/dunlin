package com.vanwaaij.dunlin.ui.theme

import androidx.compose.ui.unit.dp

/**
 * Every size the UI uses, by the name the UI uses, derived from [DesktopSizes] wherever the
 * desktop has a token for the same thing.
 *
 * Six values are **not** the desktop's, and each is a finger rather than a pointer:
 * [touchTarget], [playButton], [heartColumn], [rowHeight], [rowArt] and [artistAvatar].
 * Material's accessibility floor is a 48 dp target; the desktop's equivalents are
 * `icon_button_size` 32, `play_button_size` 40 and `row_favorite_width` 28, which are
 * mouse-sized. A phone row is also two lines (title over artist) where the desktop's is
 * one, so it cannot be `row_height` 56 tall. `apps/android/docs/theme-parity.md` lists all
 * six with the same reasons, and [gapTiny] and [mosaicCorner], which are smaller than the
 * desktop's smallest spacing token.
 */
object Dimens {
    val gutter = DesktopSizes.padding
    val gapSmall = DesktopSizes.gapSmall
    val gap = DesktopSizes.gap

    /** Two gaps: the breathing room between a shelf and the next one. */
    val gapLarge = DesktopSizes.gap * 2

    /** Smaller than `gap_small`, the desktop's smallest: inside a badge, and nowhere else. */
    val gapTiny = 4.dp

    /**
     * A track row. Two lines of text (the title at `body`, the artist at `caption`) and a
     * 44 dp cover do not fit the desktop's 56 dp one-line row, so this is the one height
     * that is a phone's and not the desktop's.
     */
    val rowHeight = 60.dp
    val rowArt = 44.dp

    /** The fixed trailing columns of a track row, in the desktop's own widths. */
    val heartColumn = 40.dp
    val qualityColumn = DesktopSizes.rowQualityWidth
    val durationColumn = DesktopSizes.rowDurationWidth

    /**
     * The trailing "more" button a row offers alongside a long-press (D-21). Not a
     * desktop token — the desktop opens its row menu from "⋯" with no fixed column of
     * its own — and narrower than [heartColumn] because this one is never the first
     * thing a finger reaches for.
     */
    val moreColumn = 32.dp

    /** A card's cover and a detail page's: the desktop's `cover_size`. */
    val albumCard = DesktopSizes.coverSize
    val detailHeaderArt = DesktopSizes.coverSize
    val artistAvatar = 52.dp

    /** The mini player is the desktop player bar's controls row, to the pixel. */
    val miniPlayerHeight = DesktopSizes.playerBarControlsRowHeight
    val miniPlayerArt = DesktopSizes.rowHeight

    /** A cap, not a size: a phone is narrower than this long before it matters. */
    val nowPlayingMaxArt = DesktopSizes.nowPlayingCoverMax

    val badgeCorner = DesktopSizes.radiusSmall

    /** The seek rail's resting thickness (`rail_height`; the desktop thickens it on hover). */
    val timelineHeight = DesktopSizes.railHeight
    val sheetHandleWidth = DesktopSizes.rowNumberWidth

    /** gpui's `border_1()`, the only border width the desktop draws. */
    val hairline = 1.dp

    /**
     * How tall a skeleton's stand-in for a line of text is (`ui/components/Skeletons.kt`).
     * Not a desktop token: the desktop has no loading skeletons, because a local library
     * list needs none. These are the ink heights of the two type steps a row uses — the
     * `body` title and the `caption` artist line — rounded to the spacing tokens that match
     * them, so a placeholder row is the height of the real row it stands in for.
     */
    val skeletonLine = DesktopSizes.gap
    val skeletonLineSmall = DesktopSizes.gapSmall

    /**
     * The three-bar playing indicator in the corner of a track row's cover
     * (`ui/components/EqualizerBars.kt`). Also not a desktop token: the desktop marks the
     * playing row by colouring its title, which this app does too — the bars are the
     * phone's addition, because a title colour is hard to find in a scrolling list held at
     * arm's length.
     */
    val equalizerBars = DesktopSizes.gap

    /** The grout of a playlist's 2x2 mosaic: a line, not a gap. */
    val mosaicCorner = 1.dp

    /** Material's accessibility floor. The desktop's `icon_button_size` is 32. */
    val touchTarget = 48.dp

    /** The desktop's `play_button_size` is 40, which is 8 dp short of being tappable. */
    val playButton = 56.dp

    /**
     * How wide the sign-in column may get. A full-width form on a tablet or a car screen
     * puts the code and the Cancel button an arm apart; the same number as the desktop's
     * login card (`crates/app-ui/src/pages/login.rs` uses 420 px).
     */
    val loginColumnMax = 420.dp

    /** Material 3 width breakpoints; see ui/nav/WidthClass.kt. */
    val mediumWidthBreakpoint = 600.dp
    val expandedWidthBreakpoint = 840.dp
    val railWidth = 80.dp
    val detailPaneMin = DesktopSizes.fieldWidth
}
