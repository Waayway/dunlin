package com.vanwaaij.dunlin.ui.nav

import androidx.compose.ui.unit.Dp
import com.vanwaaij.dunlin.ui.theme.Dimens

/**
 * Window width class at the Material 3 breakpoints (600 dp and 840 dp): phone portrait is
 * Compact, phone landscape and small tablets are Medium, tablets and unfolded foldables are
 * Expanded.
 *
 * Computed from the available width instead of taken from
 * `material3-window-size-class`, for two reasons: the library's `calculateWindowSizeClass`
 * needs an `Activity` (so a `@Preview` and a Compose test cannot use it), and this is a
 * plain function the unit tests can check. The breakpoints live in [Dimens].
 */
enum class WidthClass {
    Compact,
    Medium,
    Expanded,
    ;

    /** Compact gets the bottom bar and the mini player; wider gets the rail and player bar. */
    val usesBottomBar: Boolean get() = this == Compact

    /** Lyrics and queue sit side by side only when there is room for two panes. */
    val usesTwoPanes: Boolean get() = this == Expanded

    companion object {
        fun of(width: Dp): WidthClass = when {
            width < Dimens.mediumWidthBreakpoint -> Compact
            width < Dimens.expandedWidthBreakpoint -> Medium
            else -> Expanded
        }
    }
}
