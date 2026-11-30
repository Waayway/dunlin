@file:OptIn(androidx.compose.material3.ExperimentalMaterial3Api::class)

package com.vanwaaij.dunlin.ui.components

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.ArrowDownward
import androidx.compose.material.icons.filled.ArrowUpward
import androidx.compose.material3.Icon
import androidx.compose.material3.ListItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextAlign
import com.vanwaaij.dunlin.domain.SortDirection
import com.vanwaaij.dunlin.domain.SortKey
import com.vanwaaij.dunlin.domain.SortOrder
import com.vanwaaij.dunlin.ui.theme.Dimens

/**
 * The sort sheet for a track list: the desktop's eight keys, in the desktop's order.
 * Tapping the active key flips the direction, which is how the desktop sort menu behaves.
 *
 * [keys] comes from [com.vanwaaij.dunlin.domain.TrackSorting.keysFor], so a list with no
 * manual order (favorites, an album) does not offer "Playlist order".
 */
@Composable
fun SortSheet(
    current: SortOrder,
    keys: List<SortKey>,
    onSelect: (SortOrder) -> Unit,
    onDismiss: () -> Unit,
) {
    ModalBottomSheet(onDismissRequest = onDismiss, sheetState = rememberModalBottomSheetState()) {
        Column(Modifier.padding(bottom = Dimens.gapLarge)) {
            Text(
                text = "Sort by",
                style = MaterialTheme.typography.titleLarge,
                textAlign = TextAlign.Center,
                modifier = Modifier.padding(horizontal = Dimens.gutter, vertical = Dimens.gapSmall),
            )
            keys.forEach { key ->
                val active = key == current.key
                ListItem(
                    headlineContent = { Text(key.label) },
                    trailingContent = {
                        if (active) {
                            Icon(
                                imageVector = if (current.direction == SortDirection.Ascending) {
                                    Icons.Filled.ArrowUpward
                                } else {
                                    Icons.Filled.ArrowDownward
                                },
                                contentDescription = current.direction.name,
                            )
                        }
                    },
                    modifier = Modifier.clickableRow {
                        onSelect(
                            if (active) {
                                current.copy(direction = current.direction.flipped())
                            } else {
                                SortOrder(key = key, direction = SortDirection.Ascending)
                            },
                        )
                    },
                )
            }
        }
    }
}

private fun SortDirection.flipped(): SortDirection =
    if (this == SortDirection.Ascending) SortDirection.Descending else SortDirection.Ascending
