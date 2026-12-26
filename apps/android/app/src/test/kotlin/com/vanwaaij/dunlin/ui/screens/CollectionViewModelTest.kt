package com.vanwaaij.dunlin.ui.screens

import com.vanwaaij.dunlin.backend.BackendResult
import com.vanwaaij.dunlin.backend.fake.FakeBackend
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

/**
 * D-25: the tab survives leaving Collection and coming back, because it lives here and
 * not in the screen's own `remember` -- the nav graph keeps this ViewModel alive across
 * that round trip, the same as [state]. D-8: a reload triggered by returning to the page
 * must not blank out the rows already on screen.
 */
@OptIn(ExperimentalCoroutinesApi::class)
class CollectionViewModelTest {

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
    fun `the chosen tab is remembered until something else sets it`() = runTest(dispatcher) {
        val model = CollectionViewModel(FakeBackend())
        advanceUntilIdle()

        assertEquals(CollectionTab.Tracks, model.tab.value)
        model.setTab(CollectionTab.Albums)
        assertEquals(CollectionTab.Albums, model.tab.value)
    }

    @Test
    fun `a silent reload keeps the rows already on screen instead of showing a skeleton`() = runTest(dispatcher) {
        val model = CollectionViewModel(FakeBackend())
        advanceUntilIdle()
        val loaded = model.state.value
        assertTrue("the fixture library loaded", loaded is BackendResult.Ok)

        model.load(silently = true)
        // Between dispatch and the backend answering, state must still read the old rows.
        assertEquals(loaded, model.state.value)
        advanceUntilIdle()
        assertTrue(model.state.value is BackendResult.Ok)
    }

    @Test
    fun `a non-silent reload shows the loading skeleton again`() = runTest(dispatcher) {
        val model = CollectionViewModel(FakeBackend())
        advanceUntilIdle()

        model.load()
        assertEquals(BackendResult.Loading, model.state.value)
        advanceUntilIdle()
    }
}
