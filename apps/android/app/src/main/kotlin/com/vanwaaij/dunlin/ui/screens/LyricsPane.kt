package com.vanwaaij.dunlin.ui.screens

import android.os.SystemClock
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Animatable
import androidx.compose.foundation.interaction.DragInteraction
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.graphicsLayer
import com.vanwaaij.dunlin.backend.BackendResult
import com.vanwaaij.dunlin.domain.Lyrics
import com.vanwaaij.dunlin.ui.components.LoadingShape
import com.vanwaaij.dunlin.ui.components.ResultContent
import com.vanwaaij.dunlin.ui.components.clickableRow
import com.vanwaaij.dunlin.ui.motion.LocalReduceMotion
import com.vanwaaij.dunlin.ui.motion.Motion
import com.vanwaaij.dunlin.ui.theme.Dimens

/** The desktop's `lyrics_scroll::MANUAL_PAUSE` (D-32): how long a manual scroll holds
 * the auto-scroll back before it follows the active line again. */
private const val MANUAL_SCROLL_PAUSE_MS = 4_000L

/**
 * The lyrics pane of Now Playing. Synced lyrics highlight the active line, scroll it into
 * view and seek on a tap; unsynced lyrics are a plain list, every line at full strength
 * (D-32: there is no "active" line to contrast them against). A track with no lyrics shows
 * the backend's message, not an empty box.
 *
 * [positionMs] is a lambda read inside a `derivedStateOf`: the active line only changes
 * every few seconds, so the pane recomposes when the *line* changes rather than on every
 * position tick.
 */
@Composable
fun LyricsPane(
    lyrics: BackendResult<Lyrics>,
    positionMs: () -> Long,
    onRetry: () -> Unit,
    onSeek: (Long) -> Unit,
    modifier: Modifier = Modifier,
) {
    ResultContent(
        result = lyrics,
        onRetry = onRetry,
        modifier = modifier,
        isEmpty = { it.lines.isEmpty() },
        emptyTitle = "No lyrics for this track",
        loadingShape = LoadingShape.Lines,
    ) { value ->
        val active by remember(value) { derivedStateOf { value.activeLineAt(positionMs()) } }
        val listState = rememberLazyListState()

        // D-32: a manual scroll (a drag on the list, as opposed to `animateScrollToItem`
        // below) holds the auto-scroll back for a few seconds, so it does not fight a
        // reader who scrolled ahead or back to re-read a line.
        var manualPauseUntil by remember { mutableLongStateOf(0L) }
        LaunchedEffect(listState) {
            listState.interactionSource.interactions.collect { interaction ->
                if (interaction is DragInteraction.Start) {
                    manualPauseUntil = SystemClock.elapsedRealtime() + MANUAL_SCROLL_PAUSE_MS
                }
            }
        }
        LaunchedEffect(active) {
            val line = active ?: return@LaunchedEffect
            if (SystemClock.elapsedRealtime() < manualPauseUntil) return@LaunchedEffect
            listState.animateScrollToItem(line)
        }
        LazyColumn(
            state = listState,
            contentPadding = PaddingValues(vertical = Dimens.gapLarge),
        ) {
            itemsIndexed(
                items = value.lines,
                key = { index, _ -> index },
                contentType = { _, _ -> "lyric" },
            ) { index, line ->
                LyricLine(
                    text = line.text,
                    isActive = value.isSynced && index == active,
                    dimWhenInactive = value.isSynced,
                    // Only a synced line has a timestamp to seek to (the desktop's rule:
                    // `lyrics.rs`'s `on_click` is offered only when `line.time` is set).
                    onSeek = line.atMs?.let { atMs -> { onSeek(atMs) } },
                    modifier = Modifier.padding(
                        horizontal = Dimens.gutter,
                        vertical = Dimens.gapTiny,
                    ),
                )
            }
        }
    }
}

/**
 * One line of lyrics, which is either the one being sung or not.
 *
 * The line that is being sung grows a little, brightens to `primary` and comes up to full
 * opacity while the others sit dim; it grows from its start edge rather than its middle, so
 * a long line does not slide out from under the one above it.
 *
 * [dimWhenInactive] is false for unsynced lyrics (D-32): with no active line to contrast
 * against, dimming every line read as 2.5:1 on `onSurfaceVariant`, below the 3:1 the design
 * asks for text that matters — so an unsynced line stays at full-strength `onSurface`
 * instead. [onSeek], when given, is the desktop's "a synced line seeks on a click" (there is
 * no timestamp to seek an unsynced line to).
 *
 * A leaf composable, which is what makes this cheap: the scale and the dimming are read
 * inside `graphicsLayer`, the colour is the one value an animation has to hand a parameter,
 * and either way nothing above this line recomposes — the pane itself still only recomposes
 * when the active *line* changes, as phase 9b left it.
 */
@Composable
private fun LyricLine(
    text: String,
    isActive: Boolean,
    dimWhenInactive: Boolean,
    onSeek: (() -> Unit)?,
    modifier: Modifier = Modifier,
) {
    val reduce = LocalReduceMotion.current
    val scheme = MaterialTheme.colorScheme
    val color by animateColorAsState(
        targetValue = when {
            isActive -> scheme.primary
            dimWhenInactive -> scheme.onSurfaceVariant
            else -> scheme.onSurface
        },
        animationSpec = if (reduce) {
            Motion.Tween.instantOf<Color>()
        } else {
            Motion.Tween.feedbackOf<Color>()
        },
        label = "lyricColour",
    )
    val emphasis = remember { Animatable(if (isActive) 1f else 0f) }
    LaunchedEffect(isActive, reduce) {
        val target = if (isActive) 1f else 0f
        if (reduce) emphasis.snapTo(target) else emphasis.animateTo(target, Motion.Spring.settle)
    }
    Text(
        text = text,
        style = if (isActive) {
            MaterialTheme.typography.displayMedium
        } else {
            MaterialTheme.typography.displayLarge
        },
        color = color,
        modifier = (if (onSeek != null) modifier.clickableRow(onSeek) else modifier).graphicsLayer {
            val value = emphasis.value
            val scale = 1f + (Motion.Scale.LYRIC_ACTIVE - 1f) * value
            scaleX = scale
            scaleY = scale
            transformOrigin = TransformOrigin(pivotFractionX = 0f, pivotFractionY = 0.5f)
            alpha = if (dimWhenInactive) {
                Motion.Scale.LYRIC_DIM + (1f - Motion.Scale.LYRIC_DIM) * value
            } else {
                1f
            }
        },
    )
}
