package com.vanwaaij.dunlin.ui.components

import androidx.compose.animation.core.Animatable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.width
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Favorite
import androidx.compose.material.icons.filled.FavoriteBorder
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.vanwaaij.dunlin.domain.Track
import com.vanwaaij.dunlin.ui.LocalFavorites
import com.vanwaaij.dunlin.ui.favorites.HeartState
import com.vanwaaij.dunlin.ui.motion.LocalReduceMotion
import com.vanwaaij.dunlin.ui.motion.Motion
import com.vanwaaij.dunlin.ui.motion.pressScale
import com.vanwaaij.dunlin.ui.motion.rememberHaptics
import com.vanwaaij.dunlin.ui.theme.Dimens

/**
 * The app's only heart.
 *
 * It takes no state and no callback: both come from [LocalFavorites], which is what makes
 * the same track's heart agree in Collection, in a search result, in the queue and on the
 * album page, and what makes a tap that TIDAL refuses roll back and say so.
 *
 * Three states, because two of them would be a lie — see [HeartState]. The unknown one is
 * drawn as the same outline in `outlineVariant` (the desktop's `border`) instead of
 * `text_muted`: visibly there, visibly not an answer, and no second icon to learn.
 *
 * **The motion is the confirmation.** A like pops the heart ([Motion.Spring.pop]) and sends
 * one ring out behind it, and the phone ticks once. All three fire on the way *to* Liked
 * only — and because a refused like rolls the state back, a heart that pops and then goes
 * hollow again is exactly what a refusal looks like. Both animated values are read inside
 * `graphicsLayer`/`drawBehind`, so none of this recomposes the row.
 */
@Composable
fun FavoriteHeart(track: Track, modifier: Modifier = Modifier) {
    val favorites = LocalFavorites.current
    val view by favorites.view.collectAsStateWithLifecycle()
    val state = view.heart(track)
    val scheme = MaterialTheme.colorScheme
    val haptics = rememberHaptics()
    val reduce = LocalReduceMotion.current
    val interaction = remember { MutableInteractionSource() }

    val pop = remember { Animatable(1f) }
    val ring = remember { Animatable(0f) }
    // The heart of a track that is already liked when the row first composes must not pop:
    // scrolling a list of favourites would otherwise set off a ring on every row.
    val first = remember { arrayOf(true) }
    val liked = state == HeartState.Liked
    LaunchedEffect(liked, reduce) {
        if (first[0]) {
            first[0] = false
            return@LaunchedEffect
        }
        if (!liked || reduce) return@LaunchedEffect
        ring.snapTo(0f)
        pop.animateTo(Motion.Scale.HEART_POP, Motion.Spring.pop)
        ring.animateTo(1f, Motion.Tween.burst)
        pop.animateTo(1f, Motion.Spring.pop)
    }

    val ringColor = scheme.primary
    IconButton(
        onClick = {
            haptics.toggle()
            favorites.toggle(track)
        },
        interactionSource = interaction,
        modifier = modifier
            .width(Dimens.heartColumn)
            .drawBehind {
                val progress = ring.value
                if (progress <= 0f || progress >= 1f) return@drawBehind
                val base = size.minDimension / 4f
                drawCircle(
                    color = ringColor,
                    radius = base + base * (Motion.Scale.HEART_RING - 1f) * progress,
                    alpha = 1f - progress,
                    style = Stroke(width = Dimens.hairline.toPx()),
                )
            }
            .graphicsLayer {
                val value = pop.value
                scaleX = value
                scaleY = value
            }
            .pressScale(interaction),
    ) {
        Icon(
            imageVector = if (liked) Icons.Filled.Favorite else Icons.Filled.FavoriteBorder,
            contentDescription = when (state) {
                HeartState.Liked -> "Remove from favourites"
                HeartState.NotLiked -> "Add to favourites"
                HeartState.Unknown -> "Add to favourites, favourites not loaded yet"
            },
            tint = when (state) {
                HeartState.Liked -> scheme.primary
                HeartState.NotLiked -> scheme.onSurfaceVariant
                HeartState.Unknown -> scheme.outlineVariant
            },
        )
    }
}
