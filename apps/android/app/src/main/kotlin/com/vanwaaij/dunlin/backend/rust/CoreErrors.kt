package com.vanwaaij.dunlin.backend.rust

/**
 * The last [LIMIT] failures that crossed the FFI, newest first, for Settings > Diagnostics.
 *
 * One message is rarely enough: "nothing plays" on a phone is usually a first error that
 * explains it (a 401, a certificate failure, a region block) followed by a dozen that are
 * only consequences. A ring buffer of the recent ones is the cheapest way for that first
 * error to reach a chat message from a phone nobody here can attach a debugger to.
 *
 * Messages only — the core's own `Display` text. No token, no URL with a code in it, no
 * user name: [com.vanwaaij.dunlin.di.Diagnostics] is copied to a clipboard and pasted into
 * a chat, and that is the whole reason this is a list of sentences and not of objects.
 */
internal object CoreErrors {

    const val LIMIT = 50

    private val recent = ArrayDeque<String>(LIMIT)

    @Synchronized
    fun add(message: String) {
        // The same error repeating (a poll that keeps failing) says nothing new; counting
        // it keeps the fifty slots for fifty different facts.
        val head = recent.firstOrNull()
        if (head != null && head.substringBefore(" (x") == message) {
            recent.removeFirst()
            recent.addFirst("$message (x2)")
            return
        }
        if (head != null && head.startsWith(message) && head.endsWith(")")) {
            val times = head.substringAfterLast(" (x").dropLast(1).toIntOrNull()
            if (times != null) {
                recent.removeFirst()
                recent.addFirst("$message (x${times + 1})")
                return
            }
        }
        recent.addFirst(message)
        while (recent.size > LIMIT) recent.removeLast()
    }

    @Synchronized
    fun recent(): List<String> = recent.toList()

    @Synchronized
    fun clear() = recent.clear()
}
