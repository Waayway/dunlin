package com.vanwaaij.dunlin.ui.screens

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Animatable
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
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.graphicsLayer
import com.vanwaaij.dunlin.backend.BackendResult
import com.vanwaaij.dunlin.domain.Lyrics
import com.vanwaaij.dunlin.ui.components.LoadingShape
import com.vanwaaij.dunlin.ui.components.ResultContent
import com.vanwaaij.dunlin.ui.motion.LocalReduceMotion
import com.vanwaaij.dunlin.ui.motion.Motion
import com.vanwaaij.dunlin.ui.theme.Dimens

/**
 * The lyrics pane of Now Playing. Synced lyrics highlight the active line and scroll it
 * into view; unsynced lyrics are a plain list. A track with no lyrics shows the backend's
 * message, not an empty box.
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
        LaunchedEffect(active) {
            val line = active ?: return@LaunchedEffect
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
                    isActive = index == active,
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
 * A leaf composable, which is what makes this cheap: the scale and the dimming are read
 * inside `graphicsLayer`, the colour is the one value an animation has to hand a parameter,
 * and either way nothing above this line recomposes — the pane itself still only recomposes
 * when the active *line* changes, as phase 9b left it.
 */
@Composable
private fun LyricLine(text: String, isActive: Boolean, modifier: Modifier = Modifier) {
    val reduce = LocalReduceMotion.current
    val scheme = MaterialTheme.colorScheme
    val color by animateColorAsState(
        targetValue = if (isActive) scheme.primary else scheme.onSurfaceVariant,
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
        modifier = modifier.graphicsLayer {
            val value = emphasis.value
            val scale = 1f + (Motion.Scale.LYRIC_ACTIVE - 1f) * value
            scaleX = scale
            scaleY = scale
            transformOrigin = TransformOrigin(pivotFractionX = 0f, pivotFractionY = 0.5f)
            alpha = Motion.Scale.LYRIC_DIM + (1f - Motion.Scale.LYRIC_DIM) * value
        },
    )
}
