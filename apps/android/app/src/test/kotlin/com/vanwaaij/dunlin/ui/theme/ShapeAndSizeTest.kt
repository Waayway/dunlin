package com.vanwaaij.dunlin.ui.theme

import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * That the shapes and the sizes come from the desktop's tokens, and that the handful that
 * do not are exactly the handful [Dimens] says they are — a finger is not a pointer, and
 * that is the only reason any of them is allowed to differ.
 */
class ShapeAndSizeTest {

    @Test
    fun `the shape tiers are the desktop's four radii`() {
        assertEquals(RoundedCornerShape(DesktopSizes.radiusSmall), DunlinShapes.extraSmall)
        assertEquals(RoundedCornerShape(DesktopSizes.radius), DunlinShapes.small)
        assertEquals(RoundedCornerShape(DesktopSizes.radiusMd), DunlinShapes.medium)
        listOf(DunlinShapes.large, DunlinShapes.extraLarge)
            .forEach { assertEquals(RoundedCornerShape(DesktopSizes.radiusLg), it) }
    }

    @Test
    fun `the spacing is the desktop's spacing`() {
        assertEquals(DesktopSizes.padding, Dimens.gutter)
        assertEquals(DesktopSizes.gap, Dimens.gap)
        assertEquals(DesktopSizes.gapSmall, Dimens.gapSmall)
        assertEquals(DesktopSizes.gap * 2, Dimens.gapLarge)
    }

    @Test
    fun `the track row's trailing columns and the covers are the desktop's widths`() {
        assertEquals(DesktopSizes.rowQualityWidth, Dimens.qualityColumn)
        assertEquals(DesktopSizes.rowDurationWidth, Dimens.durationColumn)
        assertEquals(DesktopSizes.coverSize, Dimens.albumCard)
        assertEquals(DesktopSizes.coverSize, Dimens.detailHeaderArt)
        assertEquals(DesktopSizes.railHeight, Dimens.timelineHeight)
        assertEquals(DesktopSizes.radiusSmall, Dimens.badgeCorner)
        assertEquals(DesktopSizes.playerBarControlsRowHeight, Dimens.miniPlayerHeight)
    }

    @Test
    fun `the sizes that are a finger and not a pointer are the documented ones`() {
        // Each is bigger than the desktop token it stands in for, never smaller: the whole
        // reason to deviate is that a 32 dp control cannot be hit reliably.
        assertTrue(Dimens.touchTarget >= DesktopSizes.iconButtonSize)
        assertTrue(Dimens.playButton >= DesktopSizes.playButtonSize)
        assertTrue(Dimens.heartColumn >= DesktopSizes.rowFavoriteWidth)
        assertTrue(Dimens.rowHeight >= DesktopSizes.rowHeight)
        assertEquals(48.dp, Dimens.touchTarget)
    }

    @Test
    fun `a two-line row is tall enough for the type it holds`() {
        // The row height has to clear the two lines a track row draws (the title at
        // `titleMedium`/`body`, the artist at `bodySmall`/`caption`) plus its own vertical
        // padding, or the text clips on a phone whose font scale is 1. This is the
        // arithmetic that decided `rowHeight`.
        val lines: Dp = (DesktopType.body.lineHeight.value + DesktopType.caption.lineHeight.value).dp
        assertTrue(
            "rowHeight ${Dimens.rowHeight} does not clear $lines of text plus padding",
            Dimens.rowHeight >= lines + Dimens.gapTiny * 2,
        )
    }
}
