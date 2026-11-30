package com.vanwaaij.dunlin.images

/**
 * Turns a failed image load into one readable line.
 *
 * The **whole cause chain**, because the interesting part is almost never the top
 * exception: Coil reports `java.io.IOException` and the answer — "the certificate chain was
 * refused", "the host is not allowed", "no route to host" — is two causes down. The
 * desktop side learnt the same lesson in phase 9g2 (`keep the whole cause of a failed
 * request`), and this is its Kotlin twin.
 *
 * Pure, cycle-safe, and it never grows without bound.
 */
object ImageFailures {

    /** How many links of the chain are written down; deeper than this is noise. */
    const val MAX_DEPTH: Int = 6

    fun causeChain(error: Throwable?): String {
        if (error == null) return "unknown"
        val seen = HashSet<Throwable>()
        val parts = mutableListOf<String>()
        var current: Throwable? = error
        while (current != null && parts.size < MAX_DEPTH && seen.add(current)) {
            parts += describe(current)
            current = current.cause
        }
        if (current != null && !seen.contains(current)) parts += "…"
        return parts.joinToString(" <- ")
    }

    private fun describe(error: Throwable): String {
        val name = error::class.java.simpleName.ifEmpty { error::class.java.name }
        val message = error.message?.takeIf { it.isNotBlank() }
        return if (message == null) name else "$name: $message"
    }
}
