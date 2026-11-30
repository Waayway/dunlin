package com.vanwaaij.dunlin.images

import java.io.IOException
import okhttp3.Interceptor
import okhttp3.Response

/**
 * The last gate before a cover request leaves the phone: anything [CoverHost] does not
 * allow never reaches a socket.
 *
 * `CoverArt` already refuses to *build* a request for a disallowed URL, so on a working
 * build this interceptor turns nothing away. It is here because the two checks guard
 * different things: the composable's check is about what is drawn, this one is about what
 * is sent. The notification's bitmap loader, a future screen and anything else that reaches
 * this `ImageLoader` all pass through here, and none of them has to remember the rule.
 *
 * It throws rather than synthesising a 4xx response: an `IOException` is what OkHttp,
 * Coil's network fetcher and [ImageFailures] all already understand as "this call failed",
 * and its message names the URL and the reason in the one logcat line the owner would send.
 */
class CoverHostInterceptor : Interceptor {

    override fun intercept(chain: Interceptor.Chain): Response {
        val url = chain.request().url.toString()
        val verdict = CoverHost.verdict(url)
        if (verdict != CoverHost.Verdict.Allowed) {
            val reason = (verdict as? CoverHost.Verdict.Rejected)?.reason ?: "not a cover URL: $url"
            ImageCounters.rejected(reason)
            throw IOException("$REJECTED: $reason")
        }
        return chain.proceed(chain.request())
    }

    companion object {
        /** The prefix the logcat line starts with, so one grep finds every rejection. */
        const val REJECTED: String = "cover request rejected"
    }
}
