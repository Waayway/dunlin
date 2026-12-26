package com.vanwaaij.dunlin.ui.screens

import com.vanwaaij.dunlin.backend.BackendResult
import com.vanwaaij.dunlin.domain.SearchResults
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Test

/** D-9: every keystroke used to fire its own, uncancelled search. */
@OptIn(ExperimentalCoroutinesApi::class)
class SearchViewModelTest {

    private val dispatcher = StandardTestDispatcher()

    @Before
    fun installMainDispatcher() {
        Dispatchers.setMain(dispatcher)
    }

    @After
    fun removeMainDispatcher() {
        Dispatchers.resetMain()
    }

    @Test
    fun `a slow reply to an older query never overwrites a newer one`() = runTest(dispatcher) {
        val backend = ScriptedSearchBackend()
        val rockGate = backend.gate("rock")
        val rocketGate = backend.gate("rocket")
        val model = SearchViewModel(backend)

        model.onQueryChange("rock")
        advanceTimeBy(300)
        runCurrent()

        // Typing on before "rock" answers cancels its search outright.
        model.onQueryChange("rocket")
        advanceTimeBy(300)
        runCurrent()

        rocketGate.complete(SearchResults("rocket"))
        advanceUntilIdle()
        assertEquals("rocket", (model.state.value as BackendResult.Ok).value.query)

        // The stale "rock" reply finally lands -- it must not overwrite "rocket"'s.
        rockGate.complete(SearchResults("rock"))
        advanceUntilIdle()
        assertEquals(
            "a reply to an abandoned query must not reach the screen",
            "rocket",
            (model.state.value as BackendResult.Ok).value.query,
        )
    }

    @Test
    fun `the results already on screen survive a new search starting`() = runTest(dispatcher) {
        val backend = ScriptedSearchBackend()
        backend.gate("first").complete(SearchResults("first"))
        val model = SearchViewModel(backend)

        model.onQueryChange("first")
        advanceUntilIdle()
        assertEquals("first", (model.state.value as BackendResult.Ok).value.query)

        backend.gate("second")
        model.onQueryChange("second")
        // Mid-debounce: the old results must still be showing, not a loading state.
        assertEquals("first", (model.state.value as BackendResult.Ok).value.query)
    }

    @Test
    fun `a blank query cancels whatever search was in flight`() = runTest(dispatcher) {
        val backend = ScriptedSearchBackend()
        backend.gate("anything")
        val model = SearchViewModel(backend)

        model.onQueryChange("anything")
        model.onQueryChange("")
        advanceUntilIdle()

        val state = model.state.value
        assertEquals(true, (state as BackendResult.Ok).value.isEmpty)
    }
}
