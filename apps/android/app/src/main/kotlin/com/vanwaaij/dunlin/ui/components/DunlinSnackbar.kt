package com.vanwaaij.dunlin.ui.components

import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Cancel
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Snackbar
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import com.vanwaaij.dunlin.ui.theme.Dimens

/**
 * The one snackbar, drawn as the desktop draws a failure: the `surface` card the kit's
 * notification layer uses (`gpui-component/src/notification.rs:432` fills with `popover`,
 * which this app's theme maps from `surface`) with a `danger`-coloured circle-x in front of
 * the sentence (`notification.rs:52`, `IconName::CircleX` tinted `theme.danger`).
 *
 * Material's own snackbar would be the inverse of the surface — a light card in a dark app
 * — which is a convention the desktop does not have. The colours come from the scheme's
 * `inverseSurface`/`inverseOnSurface` pair, which this app maps to `surface`/`text` for
 * exactly this reason; naming them here keeps the mapping readable from the call site.
 *
 * Every message this app shows here is a failure (a refused like, an AI-blocked track, a
 * backend error), which is why the icon is unconditional.
 */
@Composable
fun DunlinSnackbarHost(state: SnackbarHostState, modifier: Modifier = Modifier) {
    SnackbarHost(state, modifier) { data ->
        Snackbar(
            modifier = Modifier.padding(Dimens.gapSmall),
            shape = MaterialTheme.shapes.medium,
            containerColor = MaterialTheme.colorScheme.inverseSurface,
            contentColor = MaterialTheme.colorScheme.inverseOnSurface,
            action = data.visuals.actionLabel?.let { label ->
                {
                    TextButton(onClick = data::performAction) {
                        Text(label, color = MaterialTheme.colorScheme.primary)
                    }
                }
            },
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Icon(
                    imageVector = Icons.Outlined.Cancel,
                    contentDescription = null,
                    tint = MaterialTheme.colorScheme.error,
                )
                Spacer(Modifier.width(Dimens.gapSmall))
                Text(data.visuals.message)
            }
        }
    }
}
