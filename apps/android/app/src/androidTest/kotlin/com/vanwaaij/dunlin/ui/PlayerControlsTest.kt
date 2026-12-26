package com.vanwaaij.dunlin.ui

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.width
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.unit.dp
import com.vanwaaij.dunlin.ui.components.PlayerActions
import com.vanwaaij.dunlin.ui.components.PlayerControls
import com.vanwaaij.dunlin.ui.player.TransportState
import com.vanwaaij.dunlin.ui.theme.DunlinTheme
import com.vanwaaij.dunlin.ui.theme.ThemeChoice
import org.junit.Rule
import org.junit.Test

/**
 * Instrumented Compose test. NOT RUN on the build host (no device, no emulator). Run it
 * with a phone attached: `./gradlew :app:connectedDebugAndroidTest`.
 *
 * D-23: all seven Now Playing buttons (shuffle, previous, play/pause, next, repeat, sleep
 * timer, equalizer) have to fit a 360 dp phone. `secondaryRow = true` is what Now Playing
 * passes — sleep timer and the equalizer move to their own row under the five transport
 * buttons, which is the fix; `assertIsDisplayed` fails if a button renders outside the
 * 360 dp box below.
 */
class PlayerControlsTest {

    @get:Rule
    val composeRule = createComposeRule()

    @Test
    fun every_button_is_displayed_in_a_360dp_width_with_the_equalizer_present() {
        composeRule.setContent {
            DunlinTheme(ThemeChoice.Dark) {
                Box(Modifier.width(360.dp)) {
                    PlayerControls(
                        transport = TransportState(),
                        actions = PlayerActions(
                            onPlayPause = {},
                            onNext = {},
                            onPrevious = {},
                            onSeek = {},
                            onCycleShuffle = {},
                            onCycleRepeat = {},
                            onOpenSleepTimer = {},
                            onOpenEqualizer = {},
                        ),
                        secondaryRow = true,
                    )
                }
            }
        }

        listOf(
            "Shuffle: Off",
            "Previous track",
            "Play",
            "Next track",
            "Repeat: Off",
            "Sleep timer",
            "Equalizer",
        ).forEach { composeRule.onNodeWithContentDescription(it).assertIsDisplayed() }
    }
}
