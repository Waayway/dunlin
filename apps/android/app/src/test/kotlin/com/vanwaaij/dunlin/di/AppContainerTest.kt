package com.vanwaaij.dunlin.di

import com.vanwaaij.dunlin.backend.BackendChoice
import org.junit.Assert.assertEquals
import org.junit.Test

/**
 * [AppContainer.requestedBackend]: the trap where a staging or release build would be stuck
 * on a backend chosen for testing, with no switch left to undo it.
 */
class AppContainerTest {

    @Test
    fun `a non-debug build ignores a stored fake backend and runs what it was assembled with`() {
        val resolved = AppContainer.requestedBackend(
            debug = false,
            stored = BackendChoice.Fake,
            fallbackId = "rust",
        )

        assertEquals(BackendChoice.Rust, resolved)
    }

    @Test
    fun `a debug build honours the stored backend`() {
        val resolved = AppContainer.requestedBackend(
            debug = true,
            stored = BackendChoice.Fake,
            fallbackId = "rust",
        )

        assertEquals(BackendChoice.Fake, resolved)
    }
}
