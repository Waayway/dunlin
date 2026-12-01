package com.vanwaaij.dunlin.ui.favorites

import com.vanwaaij.dunlin.backend.BackendResult
import com.vanwaaij.dunlin.ui.feedback.ActionFeedback
import com.vanwaaij.dunlin.ui.feedback.ActionNotice
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.TestResult
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The heart, against a scripted backend: success, refusal and rollback, a tap during the
 * load, two taps in a row, and the same id in two places.
 *
 * Nothing here touches a device, a display or TIDAL. What it proves is that the heart on
 * screen never says something the backend has not confirmed, and that a refusal always
 * produces exactly one sentence.
 *
 * The holder's scope is the test's own coroutine scope ([favoriteTest]), not
 * `backgroundScope`: in this kotlinx-coroutines version `advanceUntilIdle()` does not run
 * background work, so a holder on `backgroundScope` would make every assertion below pass
 * by never having done anything at all.
 */
@OptIn(ExperimentalCoroutinesApi::class)
class FavoriteStateTest {

    private val song = ScriptedBackend.track("1", "Low Tide")

    @Test
    fun `a like fills the heart, writes once, and reloads nothing`() =
        favoriteTest(ScriptedBackend()) { state, backend, _ ->
            state.ensureLoaded()
            advanceUntilIdle()
            assertEquals(HeartState.NotLiked, state.view.value.heart(song))

            state.toggle(song)
            // Before any coroutine has run: the heart has already moved.
            assertEquals(HeartState.Liked, state.view.value.heart(song))
            advanceUntilIdle()

            assertEquals(HeartState.Liked, state.view.value.heart(song))
            assertEquals(listOf("setFavorite(1,true)"), backend.setFavoriteCalls())
            // One library call, from the load; the toggle asked for no page and no list.
            assertEquals(1, backend.calls.count { it == "library" })
        }

    @Test
    fun `a refused like rolls back and says so once, with a retry`() =
        favoriteTest(ScriptedBackend()) { state, backend, notices ->
            backend.favoriteAnswer =
                BackendResult.Failed("HTTP 403 Forbidden: {\"userMessage\":\"no\"}")
            state.ensureLoaded()
            advanceUntilIdle()

            state.toggle(song)
            assertEquals(HeartState.Liked, state.view.value.heart(song))
            advanceUntilIdle()

            assertEquals(HeartState.NotLiked, state.view.value.heart(song))
            assertEquals(1, notices.size)
            assertEquals(
                "Couldn't like \"Low Tide\": HTTP 403 Forbidden: {\"userMessage\":\"no\"}",
                notices.single().message,
            )
            assertNotNull("a like is idempotent, so Retry is offered", notices.single().retry)
        }

    @Test
    fun `the retry button tries again and the heart lands on the second answer`() =
        favoriteTest(ScriptedBackend()) { state, backend, notices ->
            backend.favoriteAnswer = BackendResult.Failed("HTTP 503")
            state.ensureLoaded()
            advanceUntilIdle()
            state.toggle(song)
            advanceUntilIdle()

            backend.favoriteAnswer = BackendResult.Ok(Unit)
            notices.single().retry?.invoke()
            advanceUntilIdle()

            assertEquals(HeartState.Liked, state.view.value.heart(song))
            assertEquals(2, backend.setFavoriteCalls().size)
        }

    @Test
    fun `a heart tapped while the favourites load runs is never a silent no-op`() =
        favoriteTest(ScriptedBackend()) { state, backend, _ ->
            val gate = CompletableDeferred<Unit>()
            backend.libraryGate = gate
            launch { state.ensureLoaded() }
            advanceUntilIdle()
            assertEquals("the load is still running", HeartState.Unknown, state.view.value.heart(song))

            state.toggle(song)
            assertEquals(HeartState.Liked, state.view.value.heart(song))
            advanceUntilIdle()
            assertEquals(listOf("setFavorite(1,true)"), backend.setFavoriteCalls())

            // The load lands, and its snapshot predates the tap: the write still wins.
            gate.complete(Unit)
            advanceUntilIdle()
            assertEquals(HeartState.Liked, state.view.value.heart(song))
            assertTrue(state.view.value.isLoaded)
        }

    @Test
    fun `a rapid double tap ends where the last tap left it, and asks for nothing`() =
        favoriteTest(ScriptedBackend()) { state, backend, _ ->
            state.ensureLoaded()
            advanceUntilIdle()

            state.toggle(song)
            state.toggle(song)
            assertEquals(HeartState.NotLiked, state.view.value.heart(song))
            advanceUntilIdle()

            assertEquals(HeartState.NotLiked, state.view.value.heart(song))
            assertEquals(
                "two taps that cancel out are no write at all",
                emptyList<String>(),
                backend.setFavoriteCalls(),
            )
        }

    @Test
    fun `three taps in a row end liked, and are written once`() =
        favoriteTest(ScriptedBackend()) { state, backend, _ ->
            state.ensureLoaded()
            advanceUntilIdle()

            state.toggle(song)
            state.toggle(song)
            state.toggle(song)
            assertEquals(HeartState.Liked, state.view.value.heart(song))
            advanceUntilIdle()

            assertEquals(HeartState.Liked, state.view.value.heart(song))
            assertEquals(listOf("setFavorite(1,true)"), backend.setFavoriteCalls())
        }

    @Test
    fun `an unlike of a loaded favourite is written and confirmed`() =
        favoriteTest(ScriptedBackend(favoriteIds = listOf("1"))) { state, backend, _ ->
            state.ensureLoaded()
            advanceUntilIdle()
            assertEquals(HeartState.Liked, state.view.value.heart(song))

            state.toggle(song)
            advanceUntilIdle()
            assertEquals(HeartState.NotLiked, state.view.value.heart(song))
            assertEquals(listOf("setFavorite(1,false)"), backend.setFavoriteCalls())
        }

    @Test
    fun `the same id in two places is one heart`() =
        favoriteTest(ScriptedBackend()) { state, backend, _ ->
            state.ensureLoaded()
            advanceUntilIdle()
            // The same track as two rows: the album page's copy, and a queue entry whose
            // snapshot still says it was a favourite.
            val onThePage = song
            val inTheQueue = song.copy(isFavorite = true)

            state.toggle(onThePage)
            advanceUntilIdle()
            assertEquals(HeartState.Liked, state.view.value.heart(onThePage))
            assertEquals(HeartState.Liked, state.view.value.heart(inTheQueue))

            state.toggle(inTheQueue)
            advanceUntilIdle()
            assertEquals(HeartState.NotLiked, state.view.value.heart(onThePage))
            assertEquals(HeartState.NotLiked, state.view.value.heart(inTheQueue))
        }

    @Test
    fun `a failed id load tries three times, says so once, and the retry succeeds`() =
        favoriteTest(ScriptedBackend(favoriteIds = listOf("1"), libraryFailures = 3)) { state, backend, notices ->
            state.ensureLoaded()
            advanceUntilIdle()
            assertEquals(3, backend.calls.count { it == "library" })
            assertEquals(1, notices.size)
            assertEquals(
                "Couldn't load your favourites: HTTP 503 Service Unavailable: busy",
                notices.single().message,
            )
            // Not loaded, so a hollow heart is not claimed anywhere.
            assertEquals(HeartState.Unknown, state.view.value.heart(song))

            notices.single().retry?.invoke()
            advanceUntilIdle()
            assertEquals(HeartState.Liked, state.view.value.heart(song))
            assertEquals(1, notices.size)
        }

    @Test
    fun `ensureLoaded asks once however many callers there are`() =
        favoriteTest(ScriptedBackend(favoriteIds = listOf("1"))) { state, backend, _ ->
            val gate = CompletableDeferred<Unit>()
            backend.libraryGate = gate

            repeat(4) { launch { state.ensureLoaded() } }
            launch { state.load() }
            advanceUntilIdle()
            gate.complete(Unit)
            advanceUntilIdle()

            assertEquals(1, backend.calls.count { it == "library" })
            state.ensureLoaded()
            advanceUntilIdle()
            assertEquals("already loaded, so no second request", 1, backend.calls.count { it == "library" })
        }

    /**
     * One holder over [backend], with its notices recorded. The collector is a child of
     * the test coroutine and cancelled at the end, which is what lets `advanceUntilIdle()`
     * run it at all.
     */
    private fun favoriteTest(
        backend: ScriptedBackend,
        body: suspend TestScope.(FavoriteState, ScriptedBackend, List<ActionNotice>) -> Unit,
    ): TestResult = runTest {
        val feedback = ActionFeedback()
        val notices = mutableListOf<ActionNotice>()
        val collector = launch { feedback.notices.collect { notices += it } }
        val state = FavoriteState(backend, feedback, this)
        body(state, backend, notices)
        collector.cancel()
    }
}
