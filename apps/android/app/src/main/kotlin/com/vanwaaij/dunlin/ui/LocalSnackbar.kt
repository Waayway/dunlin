package com.vanwaaij.dunlin.ui

import androidx.compose.material3.SnackbarHostState
import androidx.compose.runtime.staticCompositionLocalOf

/**
 * One snackbar host for the whole app, so a screen can report "AI tracks are off: turn on
 * to play" (decision D4) or a backend failure without owning a Scaffold of its own.
 */
val LocalSnackbar = staticCompositionLocalOf { SnackbarHostState() }
