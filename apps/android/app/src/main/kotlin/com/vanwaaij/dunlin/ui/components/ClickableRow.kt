package com.vanwaaij.dunlin.ui.components

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import com.vanwaaij.dunlin.ui.motion.pressScaleClickable

/**
 * The sheet-row click: the app's press spring and Material's ripple, in the argument order
 * the sheets read best in. A named helper so a sheet row reads as one line and so every
 * sheet in the app answers a finger identically.
 *
 * It is `@Composable` because the press spring needs an `InteractionSource` it can watch;
 * every call site is already inside a composable, so nothing changed but the import.
 */
@Composable
fun Modifier.clickableRow(onClick: () -> Unit): Modifier = this.pressScaleClickable(onClick)
