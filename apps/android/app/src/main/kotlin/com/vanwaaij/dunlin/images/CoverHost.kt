package com.vanwaaij.dunlin.images

/**
 * What this app is allowed to fetch an image from — the Kotlin twin of
 * `crates/app-images/src/http_fetch.rs`'s allow-list, with the same two rules and the same
 * reason for them.
 *
 * The rules: **`https` only**, and **host exactly `resources.tidal.com`**. No other host,
 * no `http`, no suffix match. A cover URL is a string that arrives from a server, is put
 * into an image loader that writes it to a disk cache and sends it over the network; an
 * allow-list is the one cheap thing that keeps a bad string from becoming a request to
 * somewhere else. `evil.com/resources.tidal.com`, `resources.tidal.com.evil.com` and
 * `user@resources.tidal.com` are all rejected, and each has a test.
 *
 * Parsed by hand rather than with `android.net.Uri`, for the same reason the Rust side
 * does it by hand: TIDAL's image URLs are always a plain `scheme://host/path`, and a pure
 * function is one a JVM test can hold to every rule above.
 */
object CoverHost {

    /** TIDAL's cover/picture CDN — `app_images::DEFAULT_ALLOWED_HOST`. */
    const val ALLOWED_HOST: String = "resources.tidal.com"

    /**
     * The Kotlin fixture backend's own scheme (`fixture://playlist/3`). It never reaches
     * the network: [FixtureCoverFetcher] draws it. Allowed as a *model*, never as a host.
     */
    const val FIXTURE_SCHEME: String = "fixture://"

    private const val HTTPS = "https://"

    /** Why a URL was turned away, as the sentence the log and Diagnostics show. */
    sealed interface Verdict {
        /** A real TIDAL cover URL: fetch it over the network. */
        data object Allowed : Verdict

        /** A fixture URL: draw it locally, never fetch it. */
        data object Fixture : Verdict

        /** Not fetchable. [reason] is written for a human reading logcat. */
        data class Rejected(val reason: String) : Verdict
    }

    fun verdict(url: String): Verdict = when {
        url.isBlank() -> Verdict.Rejected("empty URL")
        url.startsWith(FIXTURE_SCHEME) -> Verdict.Fixture
        !url.startsWith(HTTPS) -> Verdict.Rejected("not https: $url")
        else -> hostOf(url)?.let { host ->
            if (host == ALLOWED_HOST) Verdict.Allowed else Verdict.Rejected("host not allowed: $host")
        } ?: Verdict.Rejected("no host: $url")
    }

    /** True for the one verdict that may be handed to the network fetcher. */
    fun isAllowed(url: String): Boolean = verdict(url) == Verdict.Allowed

    /**
     * The host of an `https://` URL, or null when there is none to read. A host with
     * userinfo in it (`user@host`) is deliberately *not* unwrapped: the real host of such a
     * URL is the part after the `@`, which is exactly the trick an allow-list must not fall
     * for, so the whole thing is reported and the comparison fails.
     */
    fun hostOf(url: String): String? {
        val rest = url.removePrefix(HTTPS)
        if (rest.length == url.length) return null
        val end = rest.indexOfFirst { it == '/' || it == '?' || it == '#' }
        val authority = if (end < 0) rest else rest.substring(0, end)
        return authority.ifEmpty { null }
    }
}
