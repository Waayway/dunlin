package com.vanwaaij.dunlin.ui.screens.equalizer

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Card
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import com.vanwaaij.dunlin.domain.EqEditTarget
import com.vanwaaij.dunlin.domain.OutputInfo
import com.vanwaaij.dunlin.domain.OutputProfile
import com.vanwaaij.dunlin.domain.label
import com.vanwaaij.dunlin.ui.theme.Dimens
import com.vanwaaij.dunlin.ui.theme.LocalDesktopPalette

/**
 * The top of the screen, and the owner's actual request: which output is playing, whether
 * it has its own EQ, and which of the two profiles every control below is editing.
 *
 * The semantics are the desktop's, decision D12: creating a profile copies the default at
 * that moment, removing one is immediate and without a confirmation, and editing Default
 * while the live output overrides it says so in a line rather than silently doing nothing
 * audible.
 */
@Composable
fun EqOutputSection(
    state: EqualizerState,
    onTarget: (EqEditTarget) -> Unit,
    onCreateProfile: () -> Unit,
    onRemoveProfile: (key: String, label: String) -> Unit,
    onAskForOutputName: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val palette = LocalDesktopPalette.current
    Column(modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(Dimens.gapSmall)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            state.currentOutput?.let { output ->
                EqOutputKindIcon(
                    kind = output.kind,
                    modifier = Modifier
                        .size(Dimens.touchTarget / 2)
                        .padding(end = Dimens.gapSmall),
                )
            }
            Text(
                text = EqCopy.outputLine(state.currentOutput),
                style = MaterialTheme.typography.titleMedium,
            )
        }

        val output = state.currentOutput
        if (output == null) {
            Text(
                text = EqCopy.NO_OUTPUT_BODY,
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        } else {
            EqEditTargetSelector(state = state, output = output, onTarget = onTarget)

            if (state.currentOutputHasProfile) {
                OutlinedButton(onClick = { onRemoveProfile(output.key, output.label) }) {
                    Text(EqCopy.defaultEqButton(output))
                }
            } else {
                OutlinedButton(onClick = onCreateProfile) { Text(EqCopy.separateEqButton(output)) }
            }

            if (state.editingDefaultWhileOverridden) {
                Text(
                    text = EqCopy.overriddenNote(output),
                    style = MaterialTheme.typography.bodySmall,
                    color = palette.textMuted,
                )
            }

            if (state.canAskForOutputName) {
                Card {
                    Column(
                        Modifier.padding(Dimens.gutter),
                        verticalArrangement = Arrangement.spacedBy(Dimens.gapSmall),
                    ) {
                        Text(EqOutputNaming.TITLE, style = MaterialTheme.typography.titleMedium)
                        Text(
                            text = EqOutputNaming.BODY,
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                        OutlinedButton(onClick = onAskForOutputName) { Text(EqOutputNaming.BUTTON) }
                    }
                }
            }
        }

        EqOutputsWithTheirOwnEq(profiles = state.profiles, onRemove = onRemoveProfile)
    }
}

/** "Editing: Default | This output" — the segmented control the whole screen hangs off. */
@Composable
private fun EqEditTargetSelector(
    state: EqualizerState,
    output: OutputInfo,
    onTarget: (EqEditTarget) -> Unit,
) {
    val thisOutput = EqEditTarget.Output(output.key)
    Column {
        Text("Editing", style = MaterialTheme.typography.bodyMedium)
        SingleChoiceSegmentedButtonRow(Modifier.fillMaxWidth()) {
            SegmentedButton(
                selected = state.target == EqEditTarget.Default,
                onClick = { onTarget(EqEditTarget.Default) },
                shape = SegmentedButtonDefaults.itemShape(index = 0, count = 2),
            ) { Text("Default") }
            SegmentedButton(
                selected = state.target == thisOutput,
                onClick = { onTarget(thisOutput) },
                shape = SegmentedButtonDefaults.itemShape(index = 1, count = 2),
                // Editing an output that has no profile would be editing nothing: the core
                // refuses the write (`Settings::set_target_equalizer` is a no-op without a
                // profile), so the control says so rather than accepting taps that vanish.
                enabled = state.currentOutputHasProfile,
            ) { Text("This output") }
        }
    }
}

/**
 * The list at the foot: every output with its own EQ and a Remove for each, including one
 * that is no longer connected — which is the only way to get rid of a profile for a car
 * you are not sitting in.
 */
@Composable
private fun EqOutputsWithTheirOwnEq(
    profiles: List<OutputProfile>,
    onRemove: (key: String, label: String) -> Unit,
) {
    Column(verticalArrangement = Arrangement.spacedBy(Dimens.gapSmall)) {
        Text(EqCopy.OUTPUTS_LIST_TITLE, style = MaterialTheme.typography.titleMedium)
        if (profiles.isEmpty()) {
            Text(
                text = EqCopy.OUTPUTS_LIST_EMPTY,
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            return@Column
        }
        profiles.forEach { profile ->
            Row(verticalAlignment = Alignment.CenterVertically) {
                EqOutputKindIcon(kind = profile.kind, modifier = Modifier.size(Dimens.touchTarget / 2))
                Column(
                    Modifier
                        .weight(1f)
                        .padding(start = Dimens.gapSmall),
                ) {
                    Text(profile.label, style = MaterialTheme.typography.bodyMedium)
                    Text(
                        text = profile.kind.label,
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
                TextButton(onClick = { onRemove(profile.key, profile.label) }) { Text("Remove") }
            }
        }
    }
}
