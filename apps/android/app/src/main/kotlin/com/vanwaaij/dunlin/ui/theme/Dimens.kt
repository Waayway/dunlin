package com.vanwaaij.dunlin.ui.theme

import androidx.compose.ui.unit.dp

/**
 * Every size the UI uses. Like the colours, sizes are not written inline in a screen,
 * so the whole app can be retuned from one file.
 */
object Dimens {
    val gutter = 16.dp
    val gapTiny = 4.dp
    val gapSmall = 8.dp
    val gap = 12.dp
    val gapLarge = 24.dp

    /** Track row: a fixed height keeps the trailing columns aligned in every row. */
    val rowHeight = 60.dp
    val rowArt = 44.dp

    /** The fixed trailing columns of a TrackRow, matching the desktop track list. */
    val heartColumn = 40.dp
    val qualityColumn = 52.dp
    val durationColumn = 48.dp

    val albumCard = 150.dp
    val artistAvatar = 52.dp
    val miniPlayerHeight = 64.dp
    val miniPlayerArt = 48.dp
    val detailHeaderArt = 180.dp
    val nowPlayingMaxArt = 420.dp
    val badgeCorner = 3.dp
    val timelineHeight = 4.dp
    val sheetHandleWidth = 32.dp
}
