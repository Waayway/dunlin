package com.vanwaaij.dunlin.ui

import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import com.vanwaaij.dunlin.domain.SleepTimer
import com.vanwaaij.dunlin.ui.components.SleepTimerSheet
import com.vanwaaij.dunlin.ui.theme.DunlinTheme
import com.vanwaaij.dunlin.ui.theme.ThemeChoice
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test

/**
 * Instrumented Compose test. NOT RUN on the build host (no device, no emulator). Run it
 * with a phone attached: `./gradlew :app:connectedDebugAndroidTest`.
 */
class SleepTimerSheetTest {

    @get:Rule
    val composeRule = createComposeRule()

    @Test
    fun the_sheet_offers_the_desktop_options_and_reports_the_choice() {
        var chosen: SleepTimer? = null
        composeRule.setContent {
            DunlinTheme(ThemeChoice.Dark) {
                SleepTimerSheet(
                    current = SleepTimer.Off,
                    countdown = null,
                    onSelect = { chosen = it },
                    onDismiss = {},
                )
            }
        }
        listOf("Off", "5 minutes", "15 minutes", "30 minutes", "45 minutes", "60 minutes", "End of track")
            .forEach { composeRule.onNodeWithText(it).assertIsDisplayed() }

        composeRule.onNodeWithText("30 minutes").performClick()
        assertEquals(SleepTimer.After(30), chosen)
    }
}
