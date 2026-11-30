package com.vanwaaij.dunlin.ui

import androidx.compose.runtime.staticCompositionLocalOf
import coil3.ImageLoader

/**
 * The app's one cover `ImageLoader`, from `AppContainer`, reachable by the one composable
 * that needs it.
 *
 * A composition local rather than a parameter on `CoverArt`: the loader is a process-wide
 * singleton that never changes, and threading it through ten components and every screen
 * that uses them would put an `ImageLoader` in the signature of half the UI.
 *
 * **Null is a supported value** and means "draw the placeholder": that is what a
 * `@Preview`, a JVM test and `AppContainer.forTesting` get, and it is exactly the
 * behaviour every screen had before covers existed.
 */
val LocalCoverLoader = staticCompositionLocalOf<ImageLoader?> { null }
