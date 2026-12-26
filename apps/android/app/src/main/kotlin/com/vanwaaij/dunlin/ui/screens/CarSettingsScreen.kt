package com.vanwaaij.dunlin.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Card
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import com.vanwaaij.dunlin.domain.Playlist
import com.vanwaaij.dunlin.resume.ResumeChoice
import com.vanwaaij.dunlin.resume.ResumeSettings
import com.vanwaaij.dunlin.resume.ResumeSummary
import com.vanwaaij.dunlin.ui.theme.Dimens

/**
 * Settings > Android Auto and car. The screen the owner opens when his car does not start
 * playing, so it answers three questions in order: *whose setting decides this*, *what
 * would it resume*, and *what happened last time*.
 *
 * The look is the existing Settings screen's — the same `Column`, `Dimens.gutter`
 * spacing, `titleMedium` headings, `FilterChip` rows and `HorizontalDivider`s. No new
 * colour and no new size.
 */
@Composable
fun CarSettingsScreen(
    state: CarSettingsState,
    playlists: List<Playlist>,
    onOpenAndroidAutoSettings: () -> Unit,
    onChoiceChange: (ResumeChoice) -> Unit,
    onPlaylistChange: (String) -> Unit,
    onWithinHoursChange: (Int) -> Unit,
    onFadeSecondsChange: (Int) -> Unit,
    onTestResume: () -> Unit,
    onClearStored: () -> Unit,
    modifier: Modifier = Modifier,
    contentPadding: PaddingValues = PaddingValues(),
) {
    var confirmingClear by remember { mutableStateOf(false) }

    Column(
        modifier = modifier
            .fillMaxWidth()
            .verticalScroll(rememberScrollState())
            .padding(contentPadding)
            .padding(Dimens.gutter),
        verticalArrangement = Arrangement.spacedBy(Dimens.gap),
    ) {
        Card {
            Column(
                Modifier.padding(Dimens.gutter),
                verticalArrangement = Arrangement.spacedBy(Dimens.gapSmall),
            ) {
                Text("Android Auto decides when music starts", style = MaterialTheme.typography.titleMedium)
                Text(
                    text = "Open Android Auto settings and make sure \"Start music automatically\" is on " +
                        "(Settings > Connected devices > Android Auto > Startup). Dunlin cannot turn " +
                        "that on, and must not start playing by itself when the car connects — it waits " +
                        "to be asked, then resumes what you were listening to.",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                OutlinedButton(onClick = onOpenAndroidAutoSettings) {
                    Text("Open Android Auto settings")
                }
            }
        }

        HorizontalDivider()

        Text("Will it remember?", style = MaterialTheme.typography.titleMedium)
        val summary = remember(state.stored, state.storedAgeMs, state.signedIn) {
            ResumeSummary.describe(state.stored, state.storedAgeMs, state.signedIn)
        }
        Text(summary, style = MaterialTheme.typography.bodyMedium)
        Row(horizontalArrangement = Arrangement.spacedBy(Dimens.gapSmall)) {
            OutlinedButton(onClick = onTestResume) { Text("Test resume now") }
            TextButton(onClick = { confirmingClear = true }) { Text("Clear listening state") }
        }

        HorizontalDivider()

        Text("What to resume", style = MaterialTheme.typography.titleMedium)
        Column(verticalArrangement = Arrangement.spacedBy(Dimens.gapSmall)) {
            ResumeSettingsChips(
                options = ResumeChoice.entries,
                selected = state.resume.choice,
                label = { it.label },
                onSelect = onChoiceChange,
            )
        }

        if (state.resume.choice == ResumeChoice.ChosenPlaylist) {
            Text("Playlist", style = MaterialTheme.typography.bodyMedium)
            if (playlists.isEmpty()) {
                Text(
                    "No playlists yet.",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            } else {
                ResumeSettingsChips(
                    options = playlists,
                    selected = playlists.firstOrNull { it.id.value == state.resume.playlistId },
                    label = { it.title },
                    onSelect = { onPlaylistChange(it.id.value) },
                )
            }
        }

        Text("Only if I listened within", style = MaterialTheme.typography.bodyMedium)
        ResumeSettingsChips(
            options = ResumeSettings.windowOptions,
            selected = state.resume.withinHours,
            label = { ResumeSettings.windowLabel(it) },
            onSelect = onWithinHoursChange,
        )
        Text(
            text = "Outside that window a resume request restores the session paused instead of " +
                "starting to play.",
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )

        Text("Fade in", style = MaterialTheme.typography.bodyMedium)
        ResumeSettingsChips(
            options = ResumeSettings.fadeOptions,
            selected = state.resume.fadeSeconds,
            label = { ResumeSettings.fadeLabel(it) },
            onSelect = onFadeSecondsChange,
        )

        HorizontalDivider()

        ResumeLogSection(entries = state.log)
    }

    if (confirmingClear) {
        AlertDialog(
            onDismissRequest = { confirmingClear = false },
            title = { Text("Clear the listening state?") },
            text = { Text("The car will have nothing to resume until you play something again.") },
            confirmButton = {
                TextButton(onClick = {
                    confirmingClear = false
                    onClearStored()
                }) { Text("Clear") }
            },
            dismissButton = {
                TextButton(onClick = { confirmingClear = false }) { Text("Cancel") }
            },
        )
    }
}

@Composable
private fun <T> ResumeSettingsChips(
    options: List<T>,
    selected: T?,
    label: (T) -> String,
    onSelect: (T) -> Unit,
) {
    Column(verticalArrangement = Arrangement.spacedBy(Dimens.gapSmall)) {
        options.chunked(CHIPS_PER_ROW).forEach { row ->
            Row(horizontalArrangement = Arrangement.spacedBy(Dimens.gapSmall)) {
                row.forEach { option ->
                    FilterChip(
                        selected = option == selected,
                        onClick = { onSelect(option) },
                        label = { Text(label(option)) },
                    )
                }
            }
        }
    }
}

/** The "What to resume" labels are sentences, so two per row rather than the chip row. */
private const val CHIPS_PER_ROW = 2
