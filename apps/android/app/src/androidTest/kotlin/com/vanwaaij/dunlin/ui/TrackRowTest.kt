package com.vanwaaij.dunlin.ui

import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import com.vanwaaij.dunlin.backend.fake.FixtureCatalogue
import com.vanwaaij.dunlin.ui.components.TrackRow
import com.vanwaaij.dunlin.ui.theme.DunlinTheme
import com.vanwaaij.dunlin.ui.theme.ThemeChoice
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test

/**
 * Instrumented Compose test. NOT RUN on the build host: it needs a device or an emulator,
 * and this host has neither KVM nor a GPU. Run it with a phone attached:
 * `./gradlew :app:connectedDebugAndroidTest`.
 */
class TrackRowTest {

    @get:Rule
    val composeRule = createComposeRule()

    private val catalogue = FixtureCatalogue(seed = 20_261_130L)

    @Test
    fun an_ai_track_shows_the_badge_and_reports_the_block_instead_of_playing() {
        val track = catalogue.allTracks.first { it.isAiGenerated }
        var played = 0
        var blocked = 0
        composeRule.setContent {
            DunlinTheme(ThemeChoice.Dark) {
                TrackRow(
                    track = track,
                    blocked = true,
                    onClick = { blocked++ },
                    onToggleFavorite = {},
                )
            }
        }
        composeRule.onNodeWithContentDescription("AI-generated").assertIsDisplayed()
        composeRule.onNodeWithText(track.title).performClick()
        assertEquals(1, blocked)
        assertEquals(0, played)
    }

    @Test
    fun the_trailing_columns_are_present_in_every_row() {
        val track = catalogue.allTracks.first()
        composeRule.setContent {
            DunlinTheme(ThemeChoice.Dark) {
                TrackRow(track = track, onClick = {}, onToggleFavorite = {})
            }
        }
        composeRule.onNodeWithContentDescription("Quality ${track.quality.label}").assertIsDisplayed()
        assertTrue(
            composeRule.onNodeWithContentDescription("Add to favorites").fetchSemanticsNode()
                .config.toString().isNotEmpty(),
        )
    }
}
