package com.vanwaaij.dunlin.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.material3.AlertDialog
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
import com.vanwaaij.dunlin.ui.theme.Dimens

/**
 * Settings > Account: who is signed in, and the one way out.
 *
 * The confirmation is not ceremony. Signing out throws away the stored session *and* the
 * listening state 9d writes, so the next resume request has nothing to resume — which is
 * exactly the complaint this app exists to fix, and not something to do by a mis-tap.
 */
@Composable
fun AccountSection(
    user: String?,
    onSignOut: () -> Unit,
    modifier: Modifier = Modifier,
) {
    var confirming by remember { mutableStateOf(false) }

    Column(modifier, verticalArrangement = Arrangement.spacedBy(Dimens.gapSmall)) {
        Text("Account", style = MaterialTheme.typography.titleMedium)
        Text(
            text = if (user != null) "Signed in as $user" else "Not signed in",
            style = MaterialTheme.typography.bodyMedium,
        )
        if (user != null) {
            Text(
                text = "Signing out clears the stored session, the listening state and any " +
                    "tracks kept on this device, so the car will have nothing to resume " +
                    "until you play something again.",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            OutlinedButton(
                onClick = { confirming = true },
                modifier = Modifier.defaultMinSize(minHeight = Dimens.touchTarget),
            ) {
                Text("Sign out")
            }
        }
    }

    if (confirming) {
        AlertDialog(
            onDismissRequest = { confirming = false },
            title = { Text("Sign out of Dunlin?") },
            text = {
                Text(
                    "This clears the stored sign-in, the listening state " +
                        "(\"Clear listening state\" in Android Auto and car) and any tracks " +
                        "kept on this device. You will be asked to sign in again.",
                )
            },
            confirmButton = {
                TextButton(onClick = {
                    confirming = false
                    onSignOut()
                }) {
                    Text("Sign out")
                }
            },
            dismissButton = {
                TextButton(onClick = { confirming = false }) { Text("Stay signed in") }
            },
        )
    }
}
