package com.vanwaaij.dunlin.ui.components

import androidx.compose.foundation.layout.width
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Favorite
import androidx.compose.material.icons.filled.FavoriteBorder
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.vanwaaij.dunlin.domain.Track
import com.vanwaaij.dunlin.ui.LocalFavorites
import com.vanwaaij.dunlin.ui.favorites.HeartState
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
 */
@Composable
fun FavoriteHeart(track: Track, modifier: Modifier = Modifier) {
    val favorites = LocalFavorites.current
    val view by favorites.view.collectAsStateWithLifecycle()
    val state = view.heart(track)
    val scheme = MaterialTheme.colorScheme
    IconButton(
        onClick = { favorites.toggle(track) },
        modifier = modifier.width(Dimens.heartColumn),
    ) {
        Icon(
            imageVector = if (state == HeartState.Liked) Icons.Filled.Favorite else Icons.Filled.FavoriteBorder,
            contentDescription = when (state) {
                HeartState.Liked -> "Remove from favorites"
                HeartState.NotLiked -> "Add to favorites"
                HeartState.Unknown -> "Add to favorites, favourites not loaded yet"
            },
            tint = when (state) {
                HeartState.Liked -> scheme.primary
                HeartState.NotLiked -> scheme.onSurfaceVariant
                HeartState.Unknown -> scheme.outlineVariant
            },
        )
    }
}
