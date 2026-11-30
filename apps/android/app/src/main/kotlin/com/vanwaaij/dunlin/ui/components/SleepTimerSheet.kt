@file:OptIn(androidx.compose.material3.ExperimentalMaterial3Api::class)

package com.vanwaaij.dunlin.ui.components

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Check
import androidx.compose.material3.Icon
import androidx.compose.material3.ListItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextAlign
import com.vanwaaij.dunlin.domain.SleepTimer
import com.vanwaaij.dunlin.domain.label
import com.vanwaaij.dunlin.ui.theme.Dimens

/**
 * The sleep timer sheet with exactly the desktop's options: Off, 5, 15, 30, 45, 60 minutes
 * and End of track. The list comes from [SleepTimer.options], so the two cannot drift.
 */
@Composable
fun SleepTimerSheet(
    current: SleepTimer,
    countdown: String?,
    onSelect: (SleepTimer) -> Unit,
    onDismiss: () -> Unit,
) {
    ModalBottomSheet(onDismissRequest = onDismiss, sheetState = rememberModalBottomSheetState()) {
        Column(Modifier.padding(bottom = Dimens.gapLarge)) {
            Text(
                text = "Sleep timer",
                style = MaterialTheme.typography.titleLarge,
                textAlign = TextAlign.Center,
                modifier = Modifier.padding(horizontal = Dimens.gutter, vertical = Dimens.gapSmall),
            )
            if (countdown != null && current != SleepTimer.Off) {
                Text(
                    text = "Stops in $countdown",
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.primary,
                    modifier = Modifier.padding(horizontal = Dimens.gutter, vertical = Dimens.gapTiny),
                )
            }
            SleepTimer.options.forEach { option ->
                ListItem(
                    headlineContent = { Text(option.label) },
                    trailingContent = {
                        if (option == current) {
                            Icon(Icons.Filled.Check, contentDescription = "Selected")
                        }
                    },
                    modifier = Modifier.clickableRow { onSelect(option) },
                )
            }
        }
    }
}
