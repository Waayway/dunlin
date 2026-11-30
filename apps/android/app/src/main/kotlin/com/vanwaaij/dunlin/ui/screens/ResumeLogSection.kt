package com.vanwaaij.dunlin.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import com.vanwaaij.dunlin.resume.ResumeLog
import com.vanwaaij.dunlin.resume.ResumeLogEntry
import com.vanwaaij.dunlin.resume.ResumeLogLines
import com.vanwaaij.dunlin.ui.theme.Dimens

/**
 * "Why did/didn't it start?" — the last [ResumeLog.MAX] resume decisions, newest first.
 * The owner reads this after a drive and can send the lines back; they are also in
 * `adb logcat -s DunlinCar`.
 *
 * A plain `Column` and not a `LazyColumn`: it is twenty short rows inside a screen that
 * already scrolls, and nesting a lazy list in a scrolling column is the one thing Compose
 * refuses outright.
 */
@Composable
fun ResumeLogSection(entries: List<ResumeLogEntry>, modifier: Modifier = Modifier) {
    Column(modifier, verticalArrangement = Arrangement.spacedBy(Dimens.gapSmall)) {
        Text("Why did/didn't it start?", style = MaterialTheme.typography.titleMedium)
        if (entries.isEmpty()) {
            Text(
                text = "No resume request yet. Connect the car, or press \"Test resume now\" above.",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            return@Column
        }
        entries.forEach { entry ->
            Column {
                Text(ResumeLogLines.headline(entry), style = MaterialTheme.typography.bodyMedium)
                Text(
                    text = entry.reason,
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }
    }
}
