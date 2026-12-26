package com.vanwaaij.dunlin.ui.components

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.MoreVert
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import com.vanwaaij.dunlin.domain.DurationFormat
import com.vanwaaij.dunlin.domain.Track
import com.vanwaaij.dunlin.ui.motion.pressScaleClickable
import com.vanwaaij.dunlin.ui.theme.Dimens
import com.vanwaaij.dunlin.ui.theme.numeric

/**
 * One track in a list.
 *
 * The trailing columns have fixed widths ([Dimens.heartColumn], [Dimens.qualityColumn],
 * [Dimens.durationColumn]) and the row has a fixed height, which is what keeps the hearts,
 * quality pills and durations on the same vertical lines in every row — the same rule the
 * desktop track list follows. Title and artist take the remaining space and ellipsize.
 *
 * The heart takes no callback: it reads and writes the app's one favourite holder through
 * [com.vanwaaij.dunlin.ui.LocalFavorites], which is what makes every heart for one track
 * agree and what makes a refusal visible (phase 9k). It is also the only heart in the app.
 *
 * [blocked] is the AI filter's "shown but not playable" state (decision D4): the row dims
 * and tapping it reports [com.vanwaaij.dunlin.domain.AiFilter.BLOCKED_MESSAGE] instead of
 * playing.
 *
 * [onOpenMenu], when given, is D-21's track-overflow sheet: a long-press on the whole row,
 * plus a trailing "more" button so the same action is reachable without one. Left out of
 * [trailing] (which already replaces the whole trailing column for the queue's up/down/✕
 * buttons) so a caller with its own trailing content can still offer the menu.
 */
@Composable
fun TrackRow(
    track: Track,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    isCurrent: Boolean = false,
    blocked: Boolean = false,
    leading: @Composable (() -> Unit)? = null,
    trailing: @Composable (() -> Unit)? = null,
    onOpenMenu: (() -> Unit)? = null,
) {
    val scheme = MaterialTheme.colorScheme
    val titleColor = when {
        blocked -> scheme.onSurfaceVariant
        isCurrent -> scheme.primary
        else -> scheme.onSurface
    }
    Row(
        modifier = modifier
            .fillMaxWidth()
            .height(Dimens.rowHeight)
            .pressScaleClickable(onClick, onLongClick = onOpenMenu)
            .padding(horizontal = Dimens.gutter),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (leading != null) {
            leading()
            Box(Modifier.width(Dimens.gap))
        } else {
            Box(Modifier.size(Dimens.rowArt)) {
                CoverArt(
                    url = track.coverUrl,
                    id = track.albumId.value,
                    title = track.albumTitle,
                    modifier = Modifier.size(Dimens.rowArt),
                )
                // The playing row says so in the corner of its own cover, and the bars
                // bounce only while it is actually playing (`EqualizerBars` reads
                // `LocalIsPlaying`). The title is still tinted too: this is an addition,
                // not a replacement.
                if (isCurrent) {
                    EqualizerBars(
                        Modifier
                            .align(Alignment.BottomEnd)
                            .padding(Dimens.gapTiny)
                            .size(Dimens.equalizerBars),
                    )
                }
            }
            Box(Modifier.width(Dimens.gap))
        }

        Column(Modifier.weight(1f), verticalArrangement = Arrangement.Center) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    text = track.title,
                    style = MaterialTheme.typography.titleMedium,
                    color = titleColor,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f, fill = false),
                )
                if (track.isAiGenerated) {
                    Box(Modifier.width(Dimens.gapSmall))
                    AiBadge()
                }
                if (track.isExplicit) {
                    Box(Modifier.width(Dimens.gapSmall))
                    ExplicitBadge()
                }
            }
            Text(
                text = track.artistName,
                style = MaterialTheme.typography.bodySmall,
                color = scheme.onSurfaceVariant,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }

        if (trailing != null) {
            trailing()
            return@Row
        }

        FavoriteHeart(track)
        Box(Modifier.width(Dimens.qualityColumn), contentAlignment = Alignment.Center) {
            QualityPill(track.quality)
        }
        Text(
            text = DurationFormat.clock(track.durationMs),
            style = MaterialTheme.typography.bodySmall.numeric(),
            color = scheme.onSurfaceVariant,
            textAlign = TextAlign.End,
            modifier = Modifier.width(Dimens.durationColumn),
        )
        if (onOpenMenu != null) {
            PressableIconButton(onClick = onOpenMenu, modifier = Modifier.width(Dimens.moreColumn)) {
                Icon(Icons.Filled.MoreVert, contentDescription = "More")
            }
        }
    }
}
