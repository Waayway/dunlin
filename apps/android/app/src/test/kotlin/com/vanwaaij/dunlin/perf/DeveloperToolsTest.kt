package com.vanwaaij.dunlin.perf

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** [developerToolsVisible]: the debug build only offers the developer tools. */
class DeveloperToolsTest {

    @Test
    fun `a debug build shows the developer tools`() {
        assertTrue(developerToolsVisible("debug"))
    }

    @Test
    fun `staging and release show no developer section`() {
        assertFalse(developerToolsVisible("staging"))
        assertFalse(developerToolsVisible("release"))
    }
}
