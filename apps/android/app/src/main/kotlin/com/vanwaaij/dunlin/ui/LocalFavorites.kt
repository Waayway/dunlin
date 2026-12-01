package com.vanwaaij.dunlin.ui

import androidx.compose.runtime.staticCompositionLocalOf
import com.vanwaaij.dunlin.ui.favorites.FavoriteHearts

/**
 * The app's one favourite-marks holder, for the one component that draws a heart.
 *
 * A composition local and not a parameter, for the same reason as [LocalSnackbar]: the
 * heart is eight levels below the shell, behind `TrackList`, `QueueScreen`,
 * `CollectionScreen`, `SearchScreen` and three `*Events` bundles, and a lambda threaded
 * through all of them is a lambda any one of them can quietly pass as `{}` — which is
 * exactly what the queue's "Now playing" row and Now Playing's queue pane did before
 * phase 9k.
 *
 * `static`, because the instance never changes identity: reading the marks is a
 * [kotlinx.coroutines.flow.StateFlow] collection inside the heart, so a tap invalidates
 * the hearts rather than the whole shell.
 */
val LocalFavorites = staticCompositionLocalOf { FavoriteHearts.None }
