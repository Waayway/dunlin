package com.vanwaaij.dunlin.ui.login

/**
 * The local shape check on the link the user pastes back from the hi-res (PKCE) sign-in.
 *
 * It exists so a typo costs nothing: a paste that cannot possibly be a redirect is
 * rejected here, with a sentence saying what is wrong, instead of becoming a round trip
 * and a generic backend error. The real session makes the same pre-check before any
 * network call (`crates/tidal-api/src/session.rs`,
 * `finish_login_rejects_a_redirect_url_without_a_code_before_any_network_call`), so this
 * is the same rule said earlier, not a second rule.
 *
 * Pure, so every branch is a JVM test. It deliberately does not try to validate the code
 * itself — only the backend can do that.
 */
object RedirectLink {

    /** The message to show, or null when the link looks like a redirect. */
    fun problem(pasted: String): String? {
        val link = pasted.trim()
        return when {
            link.isEmpty() -> EMPTY
            // A pasted URL is one token; a sentence around it means the wrong thing was copied.
            link.any { it.isWhitespace() } -> NOT_A_LINK
            !link.startsWith("http://", ignoreCase = true) &&
                !link.startsWith("https://", ignoreCase = true) -> NOT_A_LINK

            !link.contains("?") -> NO_CODE
            errorParameter(link) != null -> "The sign-in was refused: ${errorParameter(link)}"
            !hasParameter(link, "code") -> NO_CODE
            else -> null
        }
    }

    /** The trimmed link to hand to the backend. */
    fun clean(pasted: String): String = pasted.trim()

    /** What TIDAL puts in `?error=` when the user declines. */
    private fun errorParameter(link: String): String? =
        parameter(link, "error")?.replace('_', ' ')

    private fun hasParameter(link: String, name: String): Boolean =
        !parameter(link, name).isNullOrEmpty()

    private fun parameter(link: String, name: String): String? {
        val query = link.substringAfter('?', "").substringBefore('#')
        return query.split('&')
            .firstOrNull { it.substringBefore('=') == name }
            ?.substringAfter('=', "")
    }

    const val EMPTY = "Paste the link your browser ended up on."
    const val NOT_A_LINK = "That does not look like a link. Copy the whole address, starting with https://"
    const val NO_CODE = "That link carries no sign-in code. Make sure the browser finished signing in first."
}
