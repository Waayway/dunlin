package com.vanwaaij.dunlin.ui.screens

import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Test

/**
 * [pollingFlow]: F-11's fix for `SettingsViewModel.diagnostics`/`audioCacheUsage`, which
 * used to be read inline from the composable body — a blocking FFI/binder call on every
 * recomposition. This is the schedule and the dispatcher switch in isolation, with no
 * `SettingsStore` (and so no `android.content.SharedPreferences`) needed to build one.
 */
@OptIn(ExperimentalCoroutinesApi::class)
class PollingFlowTest {

    @Test
    fun `it reads once immediately and again every interval`() = runTest {
        val dispatcher = StandardTestDispatcher(testScheduler)
        var reads = 0
        val seen = mutableListOf<Int>()

        val job = launch {
            pollingFlow(intervalMs = 1_000L, dispatcher = dispatcher) { ++reads }.collect(seen::add)
        }

        runCurrent() // let the flow start and emit its first read with no delay
        assertEquals(listOf(1), seen)

        advanceTimeBy(1_000L)
        runCurrent()
        assertEquals(listOf(1, 2), seen)

        advanceTimeBy(2_000L)
        runCurrent()
        assertEquals(listOf(1, 2, 3, 4), seen)

        job.cancel()
    }

    @Test
    fun `cancelling stops the reads`() = runTest {
        val dispatcher = StandardTestDispatcher(testScheduler)
        var reads = 0

        val job = launch {
            pollingFlow(intervalMs = 1_000L, dispatcher = dispatcher) { reads++ }.collect { }
        }
        runCurrent()
        job.cancel()
        val afterCancel = reads

        advanceTimeBy(10_000L)
        runCurrent()
        assertEquals("no more reads once nothing collects", afterCancel, reads)
    }
}
