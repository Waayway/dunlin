package com.vanwaaij.dunlin.ui.login

import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.browser.customtabs.CustomTabsIntent
import androidx.core.net.toUri

/**
 * Opens a sign-in page. A Custom Tab first, because it keeps the user inside Dunlin, shares
 * the browser's cookies (so an already-signed-in TIDAL session needs no password) and cannot
 * be mistaken for a password box drawn by this app.
 *
 * Both fallbacks are real, not defensive noise: a phone whose only browser implements no
 * Custom Tabs service gets a plain `ACTION_VIEW`, and a phone with no browser at all gets
 * nothing — on which the URL is still on screen next to a copy button, which is why this
 * returns false instead of throwing.
 */
object SignInBrowser {

    /** True when the page was handed to something; false when the user must copy the URL. */
    fun open(context: Context, url: String): Boolean {
        val uri = url.toUri()
        return try {
            CustomTabsIntent.Builder()
                .setShowTitle(true)
                .setUrlBarHidingEnabled(false)
                .build()
                .launchUrl(context, uri)
            true
        } catch (noCustomTab: ActivityNotFoundException) {
            openInAnyBrowser(context, uri)
        }
    }

    private fun openInAnyBrowser(context: Context, uri: Uri): Boolean = try {
        context.startActivity(
            Intent(Intent.ACTION_VIEW, uri).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
        )
        true
    } catch (noBrowser: ActivityNotFoundException) {
        false
    }
}
