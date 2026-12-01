package com.vanwaaij.dunlin.ui.components

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import com.vanwaaij.dunlin.ui.theme.Dimens

/**
 * What a screen shows while the real thing is on its way: the shape of the content, in flat
 * grey, with one shimmer sweeping across all of it.
 *
 * Every skeleton here is built from the same [Dimens] the real row or card is built from —
 * `rowHeight`, `rowArt`, the three trailing column widths, `albumCard` — so the placeholder
 * and the content occupy the same space to the pixel and the list does not jump when the
 * answer arrives. That is the whole reason these are hand-written rather than a generic
 * "three grey boxes": a skeleton that is the wrong shape is a worse spinner.
 *
 * They are deliberately not interactive and carry no text, so they need no content
 * description: there is nothing here to read out that the real content will not say
 * moments later.
 */
@Composable
fun TrackListSkeleton(
    contentPadding: PaddingValues = PaddingValues(),
    rows: Int = SKELETON_ROWS,
    modifier: Modifier = Modifier,
) {
    val shimmer = rememberShimmer()
    Column(modifier.fillMaxWidth().padding(contentPadding)) {
        repeat(rows) { TrackRowSkeleton(shimmer) }
    }
}

/** One stand-in for a [TrackRow]: same height, same cover, same three trailing columns. */
@Composable
fun TrackRowSkeleton(shimmer: Shimmer, modifier: Modifier = Modifier) {
    Row(
        modifier = modifier
            .fillMaxWidth()
            .height(Dimens.rowHeight)
            .padding(horizontal = Dimens.gutter),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Bar(shimmer, Modifier.size(Dimens.rowArt), MaterialTheme.shapes.small)
        Box(Modifier.width(Dimens.gap))
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(Dimens.gapSmall)) {
            Bar(shimmer, Modifier.fillMaxWidth(TITLE_WIDTH).height(Dimens.skeletonLine))
            Bar(shimmer, Modifier.fillMaxWidth(SUBTITLE_WIDTH).height(Dimens.skeletonLineSmall))
        }
        Box(Modifier.width(Dimens.heartColumn))
        Bar(shimmer, Modifier.width(Dimens.qualityColumn).height(Dimens.skeletonLineSmall))
        Box(Modifier.width(Dimens.gap))
        Bar(shimmer, Modifier.width(Dimens.durationColumn).height(Dimens.skeletonLineSmall))
    }
}

/**
 * Home, while the shelves are on their way: two rows of cards the width of a real
 * [AlbumCard], each with its square cover and its two lines.
 */
@Composable
fun CardShelvesSkeleton(
    contentPadding: PaddingValues = PaddingValues(),
    shelves: Int = SKELETON_SHELVES,
    modifier: Modifier = Modifier,
) {
    val shimmer = rememberShimmer()
    Column(
        modifier = modifier.fillMaxWidth().padding(contentPadding).padding(Dimens.gutter),
        verticalArrangement = Arrangement.spacedBy(Dimens.gapLarge),
    ) {
        repeat(shelves) {
            Bar(shimmer, Modifier.fillMaxWidth(SHELF_TITLE_WIDTH).height(Dimens.skeletonLine))
            Row(horizontalArrangement = Arrangement.spacedBy(Dimens.gap)) {
                repeat(SKELETON_CARDS) {
                    Column(
                        modifier = Modifier.width(Dimens.albumCard),
                        verticalArrangement = Arrangement.spacedBy(Dimens.gapSmall),
                    ) {
                        Bar(
                            shimmer = shimmer,
                            modifier = Modifier.fillMaxWidth().aspectRatio(1f),
                            shape = MaterialTheme.shapes.medium,
                        )
                        Bar(shimmer, Modifier.fillMaxWidth(TITLE_WIDTH).height(Dimens.skeletonLine))
                        Bar(
                            shimmer = shimmer,
                            modifier = Modifier
                                .fillMaxWidth(SUBTITLE_WIDTH)
                                .height(Dimens.skeletonLineSmall),
                        )
                    }
                }
            }
        }
    }
}

/** Lyrics, while they are on their way: lines of text, of uneven length, like lyrics. */
@Composable
fun LinesSkeleton(
    contentPadding: PaddingValues = PaddingValues(),
    lines: Int = SKELETON_LINES,
    modifier: Modifier = Modifier,
) {
    val shimmer = rememberShimmer()
    Column(
        modifier = modifier.fillMaxWidth().padding(contentPadding).padding(Dimens.gutter),
        verticalArrangement = Arrangement.spacedBy(Dimens.gap),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        repeat(lines) { index ->
            Bar(
                shimmer = shimmer,
                modifier = Modifier
                    .fillMaxWidth(LINE_WIDTHS[index % LINE_WIDTHS.size])
                    .height(Dimens.skeletonLine),
            )
        }
    }
}

@Composable
private fun Bar(
    shimmer: Shimmer,
    modifier: Modifier = Modifier,
    shape: androidx.compose.ui.graphics.Shape = MaterialTheme.shapes.extraSmall,
) {
    Box(modifier.clip(shape).shimmer(shimmer))
}

/** A screenful on a phone, which is what a skeleton is for. */
private const val SKELETON_ROWS = 8
private const val SKELETON_SHELVES = 2
private const val SKELETON_CARDS = 3
private const val SKELETON_LINES = 7

private const val TITLE_WIDTH = 0.55f
private const val SUBTITLE_WIDTH = 0.35f
private const val SHELF_TITLE_WIDTH = 0.3f

/** Uneven on purpose: lyrics are not a grey block. */
private val LINE_WIDTHS = listOf(0.8f, 0.6f, 0.9f, 0.5f, 0.75f)
