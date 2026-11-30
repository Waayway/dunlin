package com.vanwaaij.dunlin.ui.login

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import com.vanwaaij.dunlin.ui.motion.Motion
import kotlinx.coroutines.delay

/**
 * What the shell shows while the stored session is being looked for — a continuation of the
 * window's splash theme (`@style/Theme.Dunlin.Splash`), which is why it draws nothing but
 * the background for the first [Motion.LOGIN_CHECKING_SPINNER_DELAY_MS].
 *
 * Reading a session off disk takes a few milliseconds, and a spinner that appears and
 * vanishes inside two frames reads as a flash of breakage. It only appears if the wait is
 * long enough to be noticed — which, with a Keystore-backed secret store, it occasionally is.
 */
@Composable
fun CheckingSplash(modifier: Modifier = Modifier) {
    val show by produceState(initialValue = false) {
        delay(Motion.LOGIN_CHECKING_SPINNER_DELAY_MS.toLong())
        value = true
    }
    Box(
        modifier = modifier
            .fillMaxSize()
            .semantics { contentDescription = "Checking your sign-in" },
        contentAlignment = Alignment.Center,
    ) {
        if (show) CircularProgressIndicator()
    }
}
