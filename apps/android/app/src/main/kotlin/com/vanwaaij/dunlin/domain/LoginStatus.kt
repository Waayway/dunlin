package com.vanwaaij.dunlin.domain

/**
 * Where the user is in the TIDAL sign-in, 1:1 with `dunlin_core::dto::LoginStatus`.
 *
 * Two flows reach [LoggedIn], and the desktop has both: the device code (show [userCode],
 * the user types it at [AwaitingDeviceCode.url], we poll) and the PKCE redirect (open
 * [AwaitingBrowser.url], the user pastes the URL it lands on back in). The device code is
 * the primary one on a phone; the browser flow is what gets hi-res.
 */
sealed interface LoginStatus {
    data object LoggedOut : LoginStatus

    /** Open [url]; the redirect it ends on goes back to `Backend.finishLogin`. */
    data class AwaitingBrowser(val url: String) : LoginStatus

    /** Show [userCode] and send the user to [url], then poll. */
    data class AwaitingDeviceCode(val url: String, val userCode: String) : LoginStatus

    data class LoggedIn(val user: String) : LoginStatus

    data class Failed(val reason: String) : LoginStatus
}

/** True while the app may show the catalogue rather than the sign-in screen. */
val LoginStatus.isSignedIn: Boolean get() = this is LoginStatus.LoggedIn
