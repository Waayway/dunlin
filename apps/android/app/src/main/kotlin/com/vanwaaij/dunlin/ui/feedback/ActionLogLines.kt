package com.vanwaaij.dunlin.ui.feedback

/**
 * The logcat line for a refused action: the action, the one id it is about, and the
 * **full** cause — the snackbar's 160-character cut is for the screen, not for the log.
 *
 * What may never appear here is the reason this is a pure function with its own tests: a
 * log the owner pastes into a message must carry no token, no URL query string and no id
 * beyond the track id. The core's messages are already built that way
 * (`crates/tidal-api/src/status_message.rs` keeps the status and the body and drops the
 * URL), so [safe] is a backstop rather than the first line of defence — but it is the
 * backstop that makes "paste the whole log" safe advice.
 */
object ActionLogLines {

    const val QUERY_REMOVED: String = "?<query removed>"
    const val TOKEN_REMOVED: String = "Bearer <token removed>"

    /** `LikeTrack refused (track 1234): HTTP 403 Forbidden: {"status":403,…}`. */
    fun failure(action: UserAction, subjectId: String? = null, reason: String): String {
        val about = subjectId?.takeIf { it.isNotBlank() }?.let { " (track $it)" } ?: ""
        return "${action.name} refused$about: ${safe(reason)}"
    }

    /** One line, no query strings, no bearer tokens. */
    fun safe(text: String): String {
        val oneLine = text.split(WHITESPACE).filter { it.isNotEmpty() }.joinToString(" ")
        return oneLine
            .replace(URL_QUERY) { "${it.groupValues[1]}$QUERY_REMOVED" }
            .replace(BEARER, TOKEN_REMOVED)
    }

    /** `https://api.tidal.com/v1/users/42/favorites/tracks?countryCode=NL` → path only. */
    private val URL_QUERY = Regex("(https?://[^\\s?]*)\\?\\S*")

    private val BEARER = Regex("(?i)bearer\\s+[A-Za-z0-9._~+/=-]+")

    private val WHITESPACE = Regex("\\s+")
}
