package com.vanwaaij.dunlin.ui.player

import androidx.compose.runtime.State
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.staticCompositionLocalOf

/**
 * Whether the player is playing right now, as a `State` the leaves can read.
 *
 * It is a composition local for one reason: the equalizer bars on the playing row
 * ([com.vanwaaij.dunlin.ui.components.EqualizerBars]) have to stop when playback pauses,
 * and the alternative was an `isPlaying` parameter threaded through `TrackList`, six
 * screens and eight routes — which is both a wide, mechanical diff and a new way for a
 * screen to pass the wrong thing (the lesson of phase 9k's `onToggleFavorite = {}`).
 *
 * A `State` rather than a `Boolean`, so that providing it does not recompose the shell's
 * whole subtree when playback starts: only the leaves that actually read it recompose, and
 * there are three bars of them.
 *
 * The default is "not playing", which is the right answer for a preview, a test and the
 * sign-in screen.
 */
val LocalIsPlaying = staticCompositionLocalOf<State<Boolean>> { mutableStateOf(false) }
