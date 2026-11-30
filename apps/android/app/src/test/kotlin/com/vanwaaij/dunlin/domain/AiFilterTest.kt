package com.vanwaaij.dunlin.domain

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** Decision D4, pinned down: what the filter does in each context, on and off. */
class AiFilterTest {

    private fun track(id: String, ai: Boolean, title: String = "Title $id") = Track(
        id = TrackId(id),
        title = title,
        artistName = "Artist",
        artistId = ArtistId("ar"),
        albumTitle = "Album",
        albumId = AlbumId("al"),
        durationMs = 1_000,
        quality = Quality.Lossless,
        isAiGenerated = ai,
    )

    private val human = track("1", ai = false)
    private val ai = track("2", ai = true)

    @Test
    fun `with the switch on nothing is filtered anywhere`() {
        AiContext.entries.forEach { context ->
            assertEquals(AiDecision.Allow, AiFilter.decide(ai, allowAi = true, context))
            assertEquals(AiDecision.Allow, AiFilter.decide(human, allowAi = true, context))
        }
    }

    @Test
    fun `with the switch off an AI track is hidden from playable lists and recommendations`() {
        assertEquals(AiDecision.Hide, AiFilter.decide(ai, allowAi = false, AiContext.Playable))
        assertEquals(AiDecision.Hide, AiFilter.decide(ai, allowAi = false, AiContext.Recommendation))
    }

    @Test
    fun `with the switch off search still shows the AI track, blocked`() {
        assertEquals(AiDecision.ShowBlocked, AiFilter.decide(ai, allowAi = false, AiContext.Search))
    }

    @Test
    fun `a human track is never touched`() {
        AiContext.entries.forEach { context ->
            assertEquals(AiDecision.Allow, AiFilter.decide(human, allowAi = false, context))
        }
    }

    @Test
    fun `visible drops hidden tracks and keeps order`() {
        val list = listOf(human, ai, track("3", ai = false))
        assertEquals(
            listOf("1", "3"),
            AiFilter.visible(list, allowAi = false, AiContext.Playable).map { it.id.value },
        )
        assertEquals(
            listOf("1", "2", "3"),
            AiFilter.visible(list, allowAi = false, AiContext.Search).map { it.id.value },
        )
    }

    @Test
    fun `playable never returns an AI track while the switch is off`() {
        assertEquals(emptyList<Track>(), AiFilter.playable(listOf(ai), allowAi = false))
        assertEquals(listOf(ai), AiFilter.playable(listOf(ai), allowAi = true))
    }

    @Test
    fun `isBlocked follows the switch`() {
        assertTrue(AiFilter.isBlocked(ai, allowAi = false))
        assertFalse(AiFilter.isBlocked(ai, allowAi = true))
        assertFalse(AiFilter.isBlocked(human, allowAi = false))
    }

    @Test
    fun `the message the UI shows is fixed`() {
        assertEquals("AI tracks are off: turn on to play", AiFilter.BLOCKED_MESSAGE)
    }
}
