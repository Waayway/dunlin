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
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import com.vanwaaij.dunlin.backend.BackendChoice
import com.vanwaaij.dunlin.backend.FakeOutput
import com.vanwaaij.dunlin.backend.LoginScenario
import com.vanwaaij.dunlin.di.Diagnostics
import com.vanwaaij.dunlin.di.Settings
import com.vanwaaij.dunlin.domain.AiFilter
import com.vanwaaij.dunlin.domain.AudioCacheLimit
import com.vanwaaij.dunlin.domain.AudioCacheSettings
import com.vanwaaij.dunlin.domain.AudioCacheUsage
import com.vanwaaij.dunlin.domain.BufferAhead
import com.vanwaaij.dunlin.domain.ByteFormat
import com.vanwaaij.dunlin.domain.Quality
import com.vanwaaij.dunlin.ui.components.clickableRow
import com.vanwaaij.dunlin.ui.theme.Dimens
import com.vanwaaij.dunlin.ui.theme.ThemeChoice

/**
 * Settings: the AI switch, car and equalizer entry points, streaming quality, theme and
 * reduce-motion, a short footer, Diagnostics, and — in a debug build only — the developer
 * tools (backend switch, fake sign-in, pretend output, frame stats).
 */
@Composable
fun SettingsScreen(
    settings: Settings,
    onAllowAiChange: (Boolean) -> Unit,
    onQualityChange: (Quality) -> Unit,
    onBufferAheadChange: (BufferAhead) -> Unit,
    onAutoplayChange: (Boolean) -> Unit,
    onAudioCacheEnabledChange: (Boolean) -> Unit,
    onAudioCacheLimitChange: (AudioCacheLimit) -> Unit,
    onClearAudioCache: () -> Unit,
    onCrossfadeSecsChange: (Int) -> Unit,
    onSpeedChange: (Float) -> Unit,
    onThemeChange: (ThemeChoice) -> Unit,
    onOpenCarSettings: () -> Unit,
    onOpenEqualizer: () -> Unit,
    modifier: Modifier = Modifier,
    contentPadding: PaddingValues = PaddingValues(),
    /** Who is signed in, or null; drives Settings > Account. */
    signedInAs: String? = null,
    onSignOut: () -> Unit = {},
    /** True only in a debug build; see `perf/DeveloperTools.kt`. */
    showDeveloperTools: Boolean = false,
    onBackendChange: (BackendChoice) -> Unit = {},
    onLoginScenarioChange: (LoginScenario) -> Unit = {},
    onFakeOutputChange: (FakeOutput) -> Unit = {},
    diagnostics: Diagnostics = Diagnostics.of(BackendChoice.DEFAULT, BackendChoice.DEFAULT),
    audioCacheUsage: AudioCacheUsage = AudioCacheUsage(),
    onCopyDiagnostics: () -> Unit = {},
    onOpenNotificationSettings: () -> Unit = {},
    onOpenBatterySettings: () -> Unit = {},
    onShowFrameStatsChange: (Boolean) -> Unit = {},
    onReduceMotionChange: (Boolean) -> Unit = {},
) {
    Column(
        modifier = modifier
            .fillMaxWidth()
            .verticalScroll(rememberScrollState())
            .padding(contentPadding)
            .padding(Dimens.gutter),
        verticalArrangement = Arrangement.spacedBy(Dimens.gap),
    ) {
        AccountSection(user = signedInAs, onSignOut = onSignOut)

        HorizontalDivider()

        SwitchRow(
            title = "Allow AI-generated tracks",
            body = if (settings.allowAiTracks) {
                "AI-tagged tracks play and appear everywhere."
            } else {
                AiFilter.BLOCKED_MESSAGE +
                    ". They stay out of Home and radio, and search still shows them."
            },
            checked = settings.allowAiTracks,
            onCheckedChange = onAllowAiChange,
        )

        HorizontalDivider()

        Text("Android Auto and car", style = MaterialTheme.typography.titleMedium)
        Text(
            text = "What to resume when the car asks, whether it remembered the last track, " +
                "and why playback did or did not start.",
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        OutlinedButton(onClick = onOpenCarSettings) { Text("Open car settings") }

        HorizontalDivider()

        Text("Equalizer", style = MaterialTheme.typography.titleMedium)
        Text(
            text = "A graphic, parametric EQ — points you drag, with a type, a frequency, " +
                "a gain and a Q each — plus a pre-amp. It can keep a separate curve per " +
                "output, so the car and your headphones need not be equalized the same way.",
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        OutlinedButton(onClick = onOpenEqualizer) { Text("Open equalizer") }

        HorizontalDivider()

        Text("Streaming quality", style = MaterialTheme.typography.titleMedium)
        Text(
            text = "Higher quality sounds better but uses more data: over mobile data, a " +
                "lower tier avoids burning through your plan.",
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        ChipRow(
            options = Quality.entries,
            selected = settings.quality,
            label = { it.label },
            onSelect = onQualityChange,
        )

        HorizontalDivider()

        Text("Read-ahead", style = MaterialTheme.typography.titleMedium)
        Text(
            text = "Fetch the current and next track ahead of time, so a weak connection " +
                "does not interrupt playback. Uses mobile data for the next track even if " +
                "you skip it.",
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        ChipRow(
            options = BufferAhead.entries,
            selected = settings.bufferAhead,
            label = { it.label },
            onSelect = onBufferAheadChange,
        )

        HorizontalDivider()

        Text("Crossfade", style = MaterialTheme.typography.titleMedium)
        Text(
            text = "Overlaps the next track with the one ending, instead of a hard cut.",
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        ChipRow(
            options = CROSSFADE_CHOICES_SECS,
            selected = settings.crossfadeSecs,
            label = ::crossfadeLabel,
            onSelect = onCrossfadeSecsChange,
        )

        HorizontalDivider()

        PlaybackSpeedSection(onSpeedChange = onSpeedChange)

        HorizontalDivider()

        SwitchRow(
            title = "Autoplay",
            body = "When your queue ends, keep playing similar music.",
            checked = settings.autoplay,
            onCheckedChange = onAutoplayChange,
        )

        HorizontalDivider()

        AudioCacheSection(
            settings = settings.audioCache,
            usage = audioCacheUsage,
            onEnabledChange = onAudioCacheEnabledChange,
            onLimitChange = onAudioCacheLimitChange,
            onClear = onClearAudioCache,
        )

        HorizontalDivider()

        SwitchRow(
            title = "Reduce motion",
            body = "Turns off this app's springs, cross-fades and the moving bits that " +
                "loop on their own — the equalizer on the playing row, the shimmer on a " +
                "loading list. Nothing moves except what has to. If your phone's own " +
                "\"Remove animations\" is on, all of this is already off.",
            checked = settings.reduceMotion,
            onCheckedChange = onReduceMotionChange,
        )

        HorizontalDivider()

        Text("Theme", style = MaterialTheme.typography.titleMedium)
        ChipRow(
            options = ThemeChoice.entries,
            selected = settings.theme,
            label = { it.name },
            onSelect = onThemeChange,
        )

        HorizontalDivider()

        Text(
            text = "Dunlin is an unofficial third-party client and is not affiliated with TIDAL.",
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )

        HorizontalDivider()

        DiagnosticsCard(
            diagnostics = diagnostics,
            onCopy = onCopyDiagnostics,
            onOpenNotificationSettings = onOpenNotificationSettings,
            onOpenBatterySettings = onOpenBatterySettings,
        )

        if (showDeveloperTools) {
            HorizontalDivider()

            Text("Developer", style = MaterialTheme.typography.titleMedium)
            SwitchRow(
                title = "Show frame stats",
                body = "Measures every frame and shows the janky-frame count and the worst " +
                    "frame time per screen as a small overlay. Off by default: the listener " +
                    "itself costs time on every frame.",
                checked = settings.showFrameStats,
                onCheckedChange = onShowFrameStatsChange,
            )

            Text("Backend", style = MaterialTheme.typography.titleMedium)
            Text(
                text = "Which engine the app runs on. Takes effect the next time Dunlin " +
                    "starts (force-stop it, or swipe it away and reopen).",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            BackendChoice.entries.forEach { choice ->
                Row(verticalAlignment = Alignment.CenterVertically) {
                    FilterChip(
                        selected = settings.backend == choice,
                        onClick = { onBackendChange(choice) },
                        label = { Text(choice.label) },
                    )
                    Text(
                        text = choice.summary,
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.padding(start = Dimens.gapSmall),
                    )
                }
            }

            Text("Fake sign-in", style = MaterialTheme.typography.titleMedium)
            Text(
                text = "Only the Kotlin fake obeys this. It is how every state of the " +
                    "sign-in screen can be looked at without a TIDAL account: picking a " +
                    "scenario resets the fake's session immediately, so the app drops " +
                    "straight to the login screen and plays the script.",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            LoginScenario.entries.forEach { scenario ->
                Row(verticalAlignment = Alignment.CenterVertically) {
                    FilterChip(
                        selected = settings.loginScenario == scenario,
                        onClick = { onLoginScenarioChange(scenario) },
                        label = { Text(scenario.label) },
                    )
                    Text(
                        text = scenario.summary,
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.padding(start = Dimens.gapSmall),
                    )
                }
            }

            Text("Pretend output", style = MaterialTheme.typography.titleMedium)
            Text(
                text = "Only the Kotlin fake obeys this. It is how the per-output " +
                    "equalizer can be walked through with no car and no headphones: " +
                    "picking one reports it to the backend exactly as the real route " +
                    "callback would, so Settings > Equalizer switches profile straight " +
                    "away. On the Rust backends the real output is used instead.",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            FakeOutput.entries.forEach { output ->
                Row(verticalAlignment = Alignment.CenterVertically) {
                    FilterChip(
                        selected = settings.fakeOutput == output,
                        onClick = { onFakeOutputChange(output) },
                        label = { Text(output.label) },
                    )
                    Text(
                        text = output.summary,
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.padding(start = Dimens.gapSmall),
                    )
                }
            }
        }
    }
}

/**
 * Everything someone debugging this build on a phone needs, and a button that puts it on
 * the clipboard so it can be pasted into a message. There is no other way to get a fact
 * off the owner's phone.
 *
 * D-27: the detail — the raw `backend asked:`/`native lib:`/`wake lock:` lines and the
 * notification/battery buttons — is developer material an ordinary reader does not need
 * to see by default, so it folds behind this one row. "Copy diagnostics" stays visible
 * either way: pasting the block into a message is the one thing this card is for, and it
 * should not need an extra tap to find.
 */
@Composable
private fun DiagnosticsCard(
    diagnostics: Diagnostics,
    onCopy: () -> Unit,
    onOpenNotificationSettings: () -> Unit,
    onOpenBatterySettings: () -> Unit,
) {
    var detailsOpen by remember { mutableStateOf(false) }
    Row(
        modifier = Modifier.fillMaxWidth().clickableRow { detailsOpen = !detailsOpen },
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text("Diagnostics", style = MaterialTheme.typography.titleMedium)
        Text(
            text = if (detailsOpen) "Hide details" else "Show details",
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
    OutlinedButton(onClick = onCopy) { Text("Copy diagnostics") }
    if (detailsOpen) {
        Text(
            text = diagnostics.asText().trimEnd(),
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        OutlinedButton(onClick = onOpenNotificationSettings) { Text("Open notification settings") }
        // The system's battery-optimisation LIST, never a request-to-be-exempt dialog;
        // see `notify/SystemSettingsLinks`. Shown here and nowhere else: most phones
        // need no exemption, and an app that asks for one unprompted is an app that nags.
        Text(
            text = "If music stops when the screen has been off for a while, some phones are " +
                "freezing Dunlin in the background. The battery line above says whether this " +
                "phone exempts it; the button opens the system list where that can be changed.",
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        OutlinedButton(onClick = onOpenBatterySettings) { Text("Open battery settings") }
    }
}

/**
 * Settings > "Keep played tracks" (D17/phase 22b): the switch, the size choice (visible
 * only while it is on), "Currently using X" and a "Clear audio cache" button behind a
 * confirmation — the same reasoning [AccountSection]'s sign-out confirmation has: this
 * throws away what is on disk, not something to do by a mis-tap.
 */
@Composable
private fun AudioCacheSection(
    settings: AudioCacheSettings,
    usage: AudioCacheUsage,
    onEnabledChange: (Boolean) -> Unit,
    onLimitChange: (AudioCacheLimit) -> Unit,
    onClear: () -> Unit,
) {
    var confirmingClear by remember { mutableStateOf(false) }

    SwitchRow(
        title = "Keep played tracks",
        body = "Keeps tracks you play on this device so they play without a connection " +
            "and without interruptions. Uses up to the chosen size.",
        checked = settings.enabled,
        onCheckedChange = onEnabledChange,
    )
    if (settings.enabled) {
        ChipRow(
            options = AudioCacheLimit.entries,
            selected = settings.limit,
            label = { it.label },
            onSelect = onLimitChange,
        )
        Text(
            text = "Currently using ${ByteFormat.human(usage.usageBytes)} (${usage.entryCount} tracks).",
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
    OutlinedButton(onClick = { confirmingClear = true }) { Text("Clear audio cache") }

    if (confirmingClear) {
        AlertDialog(
            onDismissRequest = { confirmingClear = false },
            title = { Text("Clear the audio cache?") },
            text = { Text("Played tracks are cached again the next time they play through.") },
            confirmButton = {
                TextButton(onClick = {
                    confirmingClear = false
                    onClear()
                }) { Text("Clear cache") }
            },
            dismissButton = {
                TextButton(onClick = { confirmingClear = false }) { Text("Cancel") }
            },
        )
    }
}

/** `CrossfadeSecs::label` (F-24): "Off" or "N s". */
private fun crossfadeLabel(secs: Int): String = if (secs <= 0) "Off" else "$secs s"

/** A handful of the 0..12 the shared core's `CrossfadeSecs` allows — a stepper has no
 * Compose Material 3 counterpart as plain as [ChipRow], and these are the round numbers
 * worth a tap. */
private val CROSSFADE_CHOICES_SECS = listOf(0, 3, 6, 9, 12)

/**
 * Settings > Playback speed (F-24). Live state, not persisted — unlike every other row
 * on this screen there is no [com.vanwaaij.dunlin.di.Settings] field behind it, so the
 * selected chip is this composable's own memory: every fresh launch (and every other
 * screen) goes back to normal speed, same as the shared core's own
 * `PlayerState::speed`.
 */
@Composable
private fun PlaybackSpeedSection(onSpeedChange: (Float) -> Unit) {
    var speed by remember { mutableStateOf(1.0f) }
    Text("Playback speed", style = MaterialTheme.typography.titleMedium)
    Text(
        text = "Changes immediately, and only for this session.",
        style = MaterialTheme.typography.bodySmall,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
    )
    ChipRow(
        options = SPEED_CHOICES,
        selected = speed,
        label = ::speedLabel,
        onSelect = {
            speed = it
            onSpeedChange(it)
        },
    )
}

/** `app_core::PlaybackSpeed::PRESETS`. */
private val SPEED_CHOICES = listOf(0.5f, 0.75f, 1.0f, 1.25f, 1.5f, 2.0f)

/** `PlaybackSpeed::label` (F-24): trims the trailing zero a whole multiplier would have. */
private fun speedLabel(speed: Float): String {
    val text = "%.2f".format(speed).trimEnd('0').trimEnd('.')
    return "${text}x"
}

@Composable
private fun SwitchRow(
    title: String,
    body: String,
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Text(title, style = MaterialTheme.typography.titleMedium)
            Text(
                text = body,
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
        Switch(checked = checked, onCheckedChange = onCheckedChange)
    }
}

@Composable
private fun <T> ChipRow(
    options: List<T>,
    selected: T,
    label: (T) -> String,
    onSelect: (T) -> Unit,
) {
    Row(horizontalArrangement = Arrangement.spacedBy(Dimens.gapSmall)) {
        options.forEach { option ->
            FilterChip(
                selected = option == selected,
                onClick = { onSelect(option) },
                label = { Text(label(option)) },
            )
        }
    }
}
