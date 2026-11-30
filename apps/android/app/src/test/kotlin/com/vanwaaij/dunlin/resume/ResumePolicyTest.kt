package com.vanwaaij.dunlin.resume

import com.vanwaaij.dunlin.domain.RepeatMode
import com.vanwaaij.dunlin.domain.ShuffleMode
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** One test per row of the table in [ResumePolicy]'s documentation. */
class ResumePolicyTest {

    private val now = 1_764_500_000_000L
    private val hour = 3_600_000L

    private fun track(id: String = "1") = ResumeTrack(
        trackId = id,
        title = "Blue Hour",
        artist = "Tern",
        album = "Blue Hour",
        artistId = "ar-1",
        albumId = "al-1",
        durationMs = 214_000,
        artworkUri = null,
        fromUserQueue = false,
    )

    private fun stored(
        playedAt: Long = now - 60_000,
        context: ResumeContext = ResumeContext(ResumeContextKind.Album, "al-1", "Blue Hour"),
    ) = ResumeSession(
        queue = listOf(track()),
        currentIndex = 0,
        positionMs = 83_000,
        shuffle = ShuffleMode.Off,
        repeat = RepeatMode.Off,
        lastPlayedAtEpochMs = playedAt,
        context = context,
    )

    private fun inputs(
        settings: ResumeSettings = ResumeSettings(),
        session: ResumeSession? = stored(),
        focus: Boolean = true,
        inCall: Boolean = false,
        forPlayback: Boolean = true,
        history: ResumeTrack? = null,
        historyAt: Long = 0,
        hasFavorites: Boolean = true,
        signedIn: Boolean = true,
    ) = ResumeInputs(
        settings = settings,
        stored = session,
        nowEpochMs = now,
        canTakeAudioFocus = focus,
        inCall = inCall,
        forPlayback = forPlayback,
        history = history,
        historyAtEpochMs = historyAt,
        hasFavorites = hasFavorites,
        signedIn = signedIn,
    )

    @Test
    fun `a signed-out app resumes nothing and says to sign in`() {
        val decision = ResumePolicy.decide(inputs(signedIn = false))
        assertTrue(decision is ResumeDecision.RestorePaused)
        val paused = decision as ResumeDecision.RestorePaused
        // null target: there is nothing to put in front of the user, which is what makes
        // the explanatory notification appear instead of a dead media session.
        assertNull(paused.target)
        assertEquals(ResumePolicy.NOT_SIGNED_IN, paused.reason)
    }

    @Test
    fun `being signed out beats a stored session, focus and the window`() {
        // Rule 0 is first on purpose: with no account there is no stream for any track, so
        // none of the later rules can make playing the right answer.
        listOf(
            inputs(signedIn = false, session = stored(playedAt = now)),
            inputs(signedIn = false, session = null),
            inputs(signedIn = false, focus = false),
            inputs(signedIn = false, inCall = true),
            inputs(signedIn = false, forPlayback = false),
            inputs(signedIn = false, session = stored(playedAt = now - 100 * hour)),
            inputs(signedIn = false, history = track("h1"), historyAt = now, session = null),
        ).forEach { input ->
            val decision = ResumePolicy.decide(input)
            assertEquals(ResumePolicy.NOT_SIGNED_IN, decision.reason)
            assertTrue(decision is ResumeDecision.RestorePaused)
        }
    }

    @Test
    fun `resume where I left off plays the stored session`() {
        val decision = ResumePolicy.decide(inputs())
        assertTrue(decision is ResumeDecision.Play)
        val play = decision as ResumeDecision.Play
        assertEquals(ResumeTarget.StoredSession(stored()), play.target)
        assertTrue(play.reason.contains("1:23"))
    }

    @Test
    fun `the notification pass never plays`() {
        val decision = ResumePolicy.decide(inputs(forPlayback = false))
        assertTrue(decision is ResumeDecision.RestorePaused)
        assertEquals(
            ResumeTarget.StoredSession(stored()),
            (decision as ResumeDecision.RestorePaused).target,
        )
    }

    @Test
    fun `the notification pass with nothing stored does nothing at all`() {
        val decision = ResumePolicy.decide(inputs(session = null, forPlayback = false))
        assertTrue(decision is ResumeDecision.Nothing)
    }

    @Test
    fun `a phone call restores paused`() {
        val decision = ResumePolicy.decide(inputs(inCall = true))
        assertTrue(decision is ResumeDecision.RestorePaused)
        assertTrue(decision.reason.contains("phone call"))
    }

    @Test
    fun `no audio focus restores paused`() {
        val decision = ResumePolicy.decide(inputs(focus = false))
        assertTrue(decision is ResumeDecision.RestorePaused)
        assertTrue(decision.reason.contains("audio focus"))
    }

    @Test
    fun `outside the listening window it restores paused instead of playing`() {
        val decision = ResumePolicy.decide(
            inputs(
                settings = ResumeSettings(withinHours = 3),
                session = stored(playedAt = now - 5 * hour),
            ),
        )
        assertTrue(decision is ResumeDecision.RestorePaused)
        assertTrue(decision.reason.contains("3h window"))
    }

    @Test
    fun `inside the listening window it plays`() {
        val decision = ResumePolicy.decide(
            inputs(
                settings = ResumeSettings(withinHours = 3),
                session = stored(playedAt = now - 2 * hour),
            ),
        )
        assertTrue(decision is ResumeDecision.Play)
    }

    @Test
    fun `the window off means no age check`() {
        val decision = ResumePolicy.decide(
            inputs(session = stored(playedAt = now - 400 * hour)),
        )
        assertTrue(decision is ResumeDecision.Play)
    }

    @Test
    fun `last context from its beginning plays the album`() {
        val decision = ResumePolicy.decide(
            inputs(settings = ResumeSettings(choice = ResumeChoice.ContextFromStart)),
        )
        val play = decision as ResumeDecision.Play
        assertEquals(
            ResumeTarget.ContextFromStart(ResumeContext(ResumeContextKind.Album, "al-1", "Blue Hour")),
            play.target,
        )
    }

    @Test
    fun `last context with no album or playlist falls back to the stored session`() {
        val decision = ResumePolicy.decide(
            inputs(
                settings = ResumeSettings(choice = ResumeChoice.ContextFromStart),
                session = stored(context = ResumeContext(ResumeContextKind.Tracks, "", "Search results")),
            ),
        )
        val play = decision as ResumeDecision.Play
        assertTrue(play.target is ResumeTarget.StoredSession)
        assertTrue(play.reason.contains("no album or playlist"))
    }

    @Test
    fun `a chosen playlist plays it`() {
        val decision = ResumePolicy.decide(
            inputs(settings = ResumeSettings(choice = ResumeChoice.ChosenPlaylist, playlistId = "pl-7")),
        )
        assertEquals(ResumeTarget.ChosenPlaylist("pl-7"), (decision as ResumeDecision.Play).target)
    }

    @Test
    fun `a chosen playlist with nothing chosen falls back to the stored session`() {
        val decision = ResumePolicy.decide(
            inputs(settings = ResumeSettings(choice = ResumeChoice.ChosenPlaylist)),
        )
        val play = decision as ResumeDecision.Play
        assertTrue(play.target is ResumeTarget.StoredSession)
        assertTrue(play.reason.contains("no playlist chosen"))
    }

    @Test
    fun `shuffle favourites shuffles favourites`() {
        val decision = ResumePolicy.decide(
            inputs(settings = ResumeSettings(choice = ResumeChoice.ShuffleFavorites)),
        )
        assertEquals(ResumeTarget.ShuffleFavorites, (decision as ResumeDecision.Play).target)
    }

    @Test
    fun `shuffle favourites with no favourites falls back to the stored session`() {
        val decision = ResumePolicy.decide(
            inputs(
                settings = ResumeSettings(choice = ResumeChoice.ShuffleFavorites),
                hasFavorites = false,
            ),
        )
        assertTrue((decision as ResumeDecision.Play).target is ResumeTarget.StoredSession)
    }

    @Test
    fun `radio from the last track uses its artist`() {
        val decision = ResumePolicy.decide(
            inputs(settings = ResumeSettings(choice = ResumeChoice.RadioFromLastTrack)),
        )
        assertEquals(
            ResumeTarget.RadioFromTrack("1", "ar-1"),
            (decision as ResumeDecision.Play).target,
        )
    }

    @Test
    fun `nothing stored falls back to the listening history`() {
        val decision = ResumePolicy.decide(inputs(session = null, history = track("9"), historyAt = now - 60_000))
        val play = decision as ResumeDecision.Play
        assertEquals(ResumeTarget.HistoryTrack(track("9")), play.target)
        assertTrue(play.reason.contains("history"))
    }

    @Test
    fun `nothing stored and a history entry outside the window restores paused`() {
        val decision = ResumePolicy.decide(
            inputs(
                settings = ResumeSettings(withinHours = 1),
                session = null,
                history = track("9"),
                historyAt = now - 5 * hour,
            ),
        )
        assertTrue(decision is ResumeDecision.RestorePaused)
        assertEquals(ResumePolicy.NOTHING_STORED, decision.reason)
    }

    @Test
    fun `nothing stored, no history, but a chosen playlist plays it`() {
        val decision = ResumePolicy.decide(
            inputs(
                settings = ResumeSettings(choice = ResumeChoice.ChosenPlaylist, playlistId = "pl-7"),
                session = null,
            ),
        )
        assertEquals(ResumeTarget.ChosenPlaylist("pl-7"), (decision as ResumeDecision.Play).target)
    }

    @Test
    fun `nothing at all restores paused with the explanatory reason`() {
        val decision = ResumePolicy.decide(inputs(session = null))
        assertTrue(decision is ResumeDecision.RestorePaused)
        assertNull((decision as ResumeDecision.RestorePaused).target)
        assertEquals(ResumePolicy.NOTHING_STORED, decision.reason)
    }

    @Test
    fun `the fade-in setting rides along on a play decision`() {
        val decision = ResumePolicy.decide(inputs(settings = ResumeSettings(fadeSeconds = 5)))
        assertEquals(5, (decision as ResumeDecision.Play).fadeSeconds)
    }

    @Test
    fun `every decision carries a reason and a verdict`() {
        listOf(
            ResumePolicy.decide(inputs()),
            ResumePolicy.decide(inputs(inCall = true)),
            ResumePolicy.decide(inputs(session = null)),
            ResumePolicy.decide(inputs(session = null, forPlayback = false)),
        ).forEach { decision ->
            assertTrue(decision.reason.isNotBlank())
            assertTrue(decision.verdict.isNotBlank())
        }
    }
}
