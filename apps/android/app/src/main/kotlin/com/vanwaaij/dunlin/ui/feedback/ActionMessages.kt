package com.vanwaaij.dunlin.ui.feedback

/**
 * The wording of a refused action, and nothing else: no state, no Android, no Compose, so
 * the sentence the owner reads on his phone is the sentence a JVM test asserts.
 *
 * A port of the desktop's `crates/app-ui/src/favorite_message.rs`, down to the two limits,
 * so a refusal reads the same on both machines. The reason comes from the core and already
 * carries the HTTP status and the first 120 characters of TIDAL's own answer
 * (`crates/tidal-api/src/status_message.rs` builds `HTTP 403 Forbidden: {"status":403,…}`
 * and deliberately leaves the URL out of it, because that URL carries the user id and a
 * query string). Nothing here adds to it; [shortReason] only keeps it to one line.
 */
object ActionMessages {

    /**
     * The longest reason a snackbar carries. `tidal-api` already cuts TIDAL's body to 120
     * characters; this is the backstop for every other string that can become a core
     * error, so one runaway message cannot fill the screen. The untruncated cause goes to
     * logcat ([ActionLogLines]).
     */
    const val REASON_CHARS: Int = 160

    /** The longest title a snackbar quotes, so the sentence stays readable. */
    const val TITLE_CHARS: Int = 60

    /** A failure with no message at all is still a failure, and must still say something. */
    const val NO_REASON: String = "no reason given"

    /**
     * `Couldn't like "Static Bloom": HTTP 403 Forbidden: {"userMessage":"nope"}`.
     *
     * For an action whose [UserAction.phrase] is null the backend's own sentence is
     * returned on its own — see the note on that field.
     */
    fun failure(action: UserAction, reason: String, subject: String? = null): String {
        val short = shortReason(reason)
        val phrase = action.phrase ?: return short
        val named = named(subject)
        val what = when {
            named != null -> " \"$named\""
            action.subjectFallback != null -> " ${action.subjectFallback}"
            else -> ""
        }
        return "Couldn't $phrase$what${action.tail}: $short"
    }

    /** One line, no runaway length, never empty. */
    fun shortReason(reason: String): String {
        val collapsed = collapse(reason)
        if (collapsed.isEmpty()) return NO_REASON
        return truncate(collapsed, REASON_CHARS)
    }

    /** A title worth quoting: one line, trimmed, cut to [TITLE_CHARS]. */
    private fun named(title: String?): String? {
        val collapsed = collapse(title ?: return null)
        return if (collapsed.isEmpty()) null else truncate(collapsed, TITLE_CHARS)
    }

    /** A JSON body can arrive pretty-printed; a snackbar is one line. */
    private fun collapse(text: String): String =
        text.split(WHITESPACE).filter { it.isNotEmpty() }.joinToString(" ")

    /**
     * Cuts on a code-point boundary and marks the cut. TIDAL's `userMessage` is localized
     * and a track title can hold anything, so cutting on a UTF-16 index would be able to
     * split a surrogate pair and produce a broken glyph.
     */
    private fun truncate(text: String, maxChars: Int): String {
        if (text.codePointCount(0, text.length) <= maxChars) return text
        return text.substring(0, text.offsetByCodePoints(0, maxChars)) + "…"
    }

    private val WHITESPACE = Regex("\\s+")
}
