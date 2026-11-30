package com.vanwaaij.dunlin.images

import java.io.IOException
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** The whole cause chain, because the answer is never the top exception. */
class ImageFailuresTest {

    @Test
    fun `the chain is written outermost first`() {
        val root = IllegalStateException("certificate unknown")
        val middle = IOException("handshake failed", root)
        val top = RuntimeException("cover failed", middle)
        assertEquals(
            "RuntimeException: cover failed <- IOException: handshake failed <- " +
                "IllegalStateException: certificate unknown",
            ImageFailures.causeChain(top),
        )
    }

    @Test
    fun `an exception with no message is named by its class`() {
        assertEquals("IOException", ImageFailures.causeChain(IOException()))
    }

    @Test
    fun `a blank message is treated as no message`() {
        assertEquals("IOException", ImageFailures.causeChain(IOException("  ")))
    }

    @Test
    fun `null is not a crash`() {
        assertEquals("unknown", ImageFailures.causeChain(null))
    }

    @Test
    fun `a cycle does not hang`() {
        val first = IOException("first")
        val second = IOException("second", first)
        first.initCause(second)
        val chain = ImageFailures.causeChain(second)
        assertTrue(chain, chain.contains("first"))
        assertTrue(chain, chain.contains("second"))
    }

    @Test
    fun `a very deep chain is cut off`() {
        var error: Throwable = IOException("deepest")
        repeat(20) { error = IOException("level $it", error) }
        val chain = ImageFailures.causeChain(error)
        assertEquals(ImageFailures.MAX_DEPTH, chain.split(" <- ").count { !it.contains("…") })
        assertTrue(chain.endsWith("…"))
    }
}
