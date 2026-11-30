package com.vanwaaij.dunlin.ui.login

/**
 * Every state the sign-in can be in, and nothing else. The screen is a `when` over this
 * type, the shell routes on it, and [LoginViewModel] is the only thing that writes it.
 *
 * | state | how it is reached | what the user sees |
 * | --- | --- | --- |
 * | [Checking] | the first composition, while `restoreSession()` runs | the splash |
 * | [LoggedOut] | no stored session, or Cancel, or a sign-out | the two sign-in choices |
 * | [Waiting] | a start call is in flight | a spinner on the button |
 * | [DeviceCode] | `startDeviceLogin()` returned a code | the code, the URL, the countdown |
 * | [PkceAwaitingPaste] | `startLogin()` returned a browser URL | the paste box |
 * | [Verifying] | a pasted link is being checked by the backend | a spinner |
 * | [Failed] | any backend failure, on any step | the message and a retry |
 * | [Expired] | the device code's clock ran out before approval | "ask for a new code" |
 * | [LoggedIn] | a poll or a paste came back signed in | the shell, not this screen |
 */
sealed interface LoginUiState {

    data object Checking : LoginUiState

    data object LoggedOut : LoginUiState

    /** A start call is in flight. Separate from [Checking] so the splash is not re-shown. */
    data object Waiting : LoginUiState

    /**
     * The primary flow. [expiresAtMs] is on the same clock as [LoginViewModel]'s, so the
     * countdown survives a rotation: it is a deadline, not a remaining duration.
     * [polling] is false only while a poll call is actually out, which is what stops a
     * second tap from starting a second loop.
     */
    data class DeviceCode(
        val userCode: String,
        val verificationUrl: String,
        val expiresAtMs: Long,
        val polling: Boolean,
    ) : LoginUiState

    /** The secondary, hi-res flow: the browser is open and the redirect link is wanted. */
    data class PkceAwaitingPaste(val url: String) : LoginUiState

    data object Verifying : LoginUiState

    /** [retry] names which flow to start again, so "Try again" never guesses. */
    data class Failed(val message: String, val retry: LoginFlow) : LoginUiState

    data object Expired : LoginUiState

    data class LoggedIn(val user: String) : LoginUiState
}

/** Which of the two sign-ins a retry should restart. */
enum class LoginFlow { DeviceCode, Pkce }

/** True while there is something to cancel — which is also what back does on this screen. */
val LoginUiState.canCancel: Boolean
    get() = this is LoginUiState.DeviceCode ||
        this is LoginUiState.PkceAwaitingPaste ||
        this is LoginUiState.Waiting ||
        this is LoginUiState.Verifying

/** True while the shell may be shown instead of the login screen. */
val LoginUiState.isSignedIn: Boolean get() = this is LoginUiState.LoggedIn
