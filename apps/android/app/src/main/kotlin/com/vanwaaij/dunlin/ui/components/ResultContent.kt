@file:OptIn(androidx.compose.material3.ExperimentalMaterial3Api::class)

package com.vanwaaij.dunlin.ui.components

import androidx.compose.animation.core.Animatable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.text.style.TextAlign
import com.vanwaaij.dunlin.backend.BackendResult
import com.vanwaaij.dunlin.ui.motion.LocalReduceMotion
import com.vanwaaij.dunlin.ui.motion.Motion
import com.vanwaaij.dunlin.ui.theme.Dimens

/** Which skeleton a screen shows while it waits. See `ui/components/Skeletons.kt`. */
enum class LoadingShape { Rows, Cards, Lines }

/**
 * The loading / error / empty wrapper every screen uses, so no screen can ever be blank.
 *
 * **Loading is a skeleton, not a spinner** (phase 9c). A spinner says "something is
 * happening"; a skeleton says "a list of tracks is coming, and this is where it will be",
 * and because the placeholder is built from the same [Dimens] as the real rows, nothing
 * moves when the answer lands. That matters more now than it did against the fake backend:
 * real TIDAL over a phone network takes long enough to be seen.
 *
 * The content then fades in over [Motion.SKELETON_FADE_MS]. The fade is read inside
 * `graphicsLayer`, and the `Animatable` is remembered in the `Ok` branch — so it is created
 * when that branch first composes, which is exactly when the content arrives, and it costs
 * nothing on the recompositions after that.
 *
 * The error text is whatever the backend put in [BackendResult.Failed]: the backend owns
 * the wording, the UI only adds a retry button.
 *
 * [onRefresh], when given, wraps everything in a [PullToRefreshBox] (D-8): the page a
 * phone's own pull gesture refreshes, on top of whatever already reloads it silently on
 * re-entry. Left `null` (the default) a screen draws exactly as before.
 */
@Composable
fun <T> ResultContent(
    result: BackendResult<T>,
    onRetry: () -> Unit,
    modifier: Modifier = Modifier,
    isEmpty: (T) -> Boolean = { false },
    emptyTitle: String = "Nothing here yet",
    emptyBody: String? = null,
    loadingShape: LoadingShape = LoadingShape.Rows,
    contentPadding: PaddingValues = PaddingValues(),
    isRefreshing: Boolean = false,
    onRefresh: (() -> Unit)? = null,
    content: @Composable (T) -> Unit,
) {
    if (onRefresh == null) {
        ResultBody(result, onRetry, modifier, isEmpty, emptyTitle, emptyBody, loadingShape, contentPadding, content)
        return
    }
    PullToRefreshBox(isRefreshing = isRefreshing, onRefresh = onRefresh, modifier = modifier) {
        ResultBody(result, onRetry, Modifier, isEmpty, emptyTitle, emptyBody, loadingShape, contentPadding, content)
    }
}

@Composable
private fun <T> ResultBody(
    result: BackendResult<T>,
    onRetry: () -> Unit,
    modifier: Modifier,
    isEmpty: (T) -> Boolean,
    emptyTitle: String,
    emptyBody: String?,
    loadingShape: LoadingShape,
    contentPadding: PaddingValues,
    content: @Composable (T) -> Unit,
) {
    when (result) {
        BackendResult.Loading -> when (loadingShape) {
            LoadingShape.Rows -> TrackListSkeleton(modifier, contentPadding)
            LoadingShape.Cards -> CardShelvesSkeleton(modifier, contentPadding)
            LoadingShape.Lines -> LinesSkeleton(modifier, contentPadding)
        }

        is BackendResult.Failed -> CenteredMessage(modifier) {
            Message(title = "Could not load this", body = result.message)
            Box(Modifier.height(Dimens.gap))
            Button(onClick = onRetry) { Text("Try again") }
        }

        is BackendResult.Ok -> if (isEmpty(result.value)) {
            CenteredMessage(modifier) { Message(title = emptyTitle, body = emptyBody) }
        } else {
            FadeIn { content(result.value) }
        }
    }
}

/**
 * The skeleton-to-content cross-fade. Its own composable so the `Animatable` belongs to the
 * content's own slot in the composition: it is born when the content is.
 */
@Composable
private fun FadeIn(content: @Composable () -> Unit) {
    val reduce = LocalReduceMotion.current
    val alpha = remember { Animatable(if (reduce) 1f else 0f) }
    LaunchedEffect(Unit) {
        if (!reduce) alpha.animateTo(1f, Motion.Tween.crossfade)
    }
    Box(Modifier.graphicsLayer { this.alpha = alpha.value }) { content() }
}

@Composable
private fun CenteredMessage(modifier: Modifier, content: @Composable () -> Unit) {
    Column(
        modifier = modifier.fillMaxSize().padding(Dimens.gapLarge),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        content()
    }
}

@Composable
private fun Message(title: String, body: String?) {
    Text(
        text = title,
        style = MaterialTheme.typography.titleMedium,
        textAlign = TextAlign.Center,
    )
    if (body != null) {
        Text(
            text = body,
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            textAlign = TextAlign.Center,
            modifier = Modifier.padding(top = Dimens.gapSmall),
        )
    }
}
