package com.vanwaaij.dunlin.ui.components

import androidx.compose.foundation.clickable
import androidx.compose.ui.Modifier

/**
 * `Modifier.clickable` with the argument order the sheets read best in. A named helper so
 * a sheet row reads as one line and the ripple is identical in every sheet.
 */
fun Modifier.clickableRow(onClick: () -> Unit): Modifier = this.clickable(onClick = onClick)
