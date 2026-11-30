package com.vanwaaij.dunlin.ui.login

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.vanwaaij.dunlin.backend.Backend
import com.vanwaaij.dunlin.backend.BackendResult
import com.vanwaaij.dunlin.domain.LoginStatus
import kotlinx.coroutines.Job
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch

/**
 * The one place that decides whether this app is signed in.
 *
 * It owns the whole sign-in: the `restoreSession()` on start, both flows, the device-code
 * polling job, the sign-out, and the single [state] the shell routes on. The shell creates
 * it once ([com.vanwaaij.dunlin.ui.DunlinApp]) and hands it down, so no screen decides for
 * itself whether the user is signed in and a rotation changes nothing — the ViewModel
 * outlives the Activity and the polling job with it.
 *
 * Three properties are worth stating because they are what the tests pin:
 *
 * - **nothing throws into the UI.** Every call goes through [Backend], which answers with a
 *   [BackendResult]; a failure becomes [LoginUiState.Failed] with the backend's own message
 *   and a retry. No stack trace reaches a screen.
 * - **no busy loop.** The poll loop sleeps for the interval the backend reports
 *   ([Backend.deviceLoginTiming]), or for whatever is left until the code expires when that
 *   is shorter, and then stops. A cancel, a back press or the ViewModel being cleared
 *   cancels the job.
 * - **double taps are free.** Every entry point replaces the one [job], so a second tap can
 *   only ever restart the flow, never run a second one beside it.
 *
 * [clock] and the dispatcher come from outside so the tests run in virtual time: the
 * five-minute expiry of a real device code is a few lines of `advanceTimeBy`.
 */
class LoginViewModel(
    private val backend: Backend,
    /** Called after a successful sign-out; the resume store is cleared there (phase 9d). */
    private val onSignedOut: suspend () -> Unit = {},
    private val clock: () -> Long = System::currentTimeMillis,
) : ViewModel() {

    private val _state = MutableStateFlow<LoginUiState>(LoginUiState.Checking)

    /** The shell's routing input and the login screen's state, in that order of importance. */
    val state: StateFlow<LoginUiState> = _state.asStateFlow()

    /**
     * The one job: restoring, starting, polling, verifying or signing out. Replacing it is
     * how a second tap is made harmless, and cancelling it is how back and `onCleared`
     * stop the polling.
     */
    private var job: Job? = null

    init {
        restore()
    }

    /**
     * The clock the deadlines in [state] are on. The countdown has to read the same clock
     * the machine measured the expiry with, or it would count down to the wrong moment.
     */
    fun now(): Long = clock()

    /** `Checking` until a stored session has been looked for. Local only; no network. */
    fun restore() = replaceJob {
        _state.value = LoginUiState.Checking
        // The result is advisory: "nothing was stored" is the ordinary answer on a fresh
        // install and must not look like an error. The status afterwards is what decides.
        backend.restoreSession()
        _state.value = statusOrLoggedOut()
    }

    /** The primary flow. Asks for a code, then polls by itself until something happens. */
    fun startDeviceLogin() = replaceJob {
        _state.value = LoginUiState.Waiting
        when (val started = backend.startDeviceLogin()) {
            is BackendResult.Failed -> _state.value = failed(started.message, LoginFlow.DeviceCode)
            else -> pollUntilDecided()
        }
    }

    /** The secondary, hi-res flow: open the URL, come back with the link it landed on. */
    fun startPkceLogin() = replaceJob {
        _state.value = LoginUiState.Waiting
        when (val started = backend.startLogin()) {
            is BackendResult.Failed -> _state.value = failed(started.message, LoginFlow.Pkce)
            else -> _state.value = when (val status = backend.loginStatus()) {
                is LoginStatus.AwaitingBrowser -> LoginUiState.PkceAwaitingPaste(status.url)
                is LoginStatus.LoggedIn -> LoginUiState.LoggedIn(status.user)
                is LoginStatus.Failed -> failed(status.reason, LoginFlow.Pkce)
                else -> failed(NO_BROWSER_URL, LoginFlow.Pkce)
            }
        }
    }

    /**
     * Finishes the hi-res flow with the link the user pasted. The shape is checked locally
     * first ([RedirectLink]), so an obviously wrong paste never becomes a network call.
     */
    fun submitRedirectLink(pasted: String) {
        val problem = RedirectLink.problem(pasted)
        if (problem != null) {
            _state.value = failed(problem, LoginFlow.Pkce)
            return
        }
        replaceJob {
            _state.value = LoginUiState.Verifying
            when (val finished = backend.finishLogin(RedirectLink.clean(pasted))) {
                is BackendResult.Failed -> _state.value = failed(finished.message, LoginFlow.Pkce)
                else -> _state.value = signedInOr(LoginFlow.Pkce)
            }
        }
    }

    /** Cancel, or back from a flow in progress: stop polling and go back to the choices. */
    fun cancel() = replaceJob {
        _state.value = LoginUiState.LoggedOut
    }

    /** "Try again" on a failure or an expiry: restart the flow that got there. */
    fun retry(flow: LoginFlow) {
        when (flow) {
            LoginFlow.DeviceCode -> startDeviceLogin()
            LoginFlow.Pkce -> startPkceLogin()
        }
    }

    /**
     * Settings > Account. The sign-out is the backend's; clearing the listening state is
     * [onSignedOut]'s, so the store that 9d writes does not outlive the account that filled
     * it. A failure leaves the user signed in and says why.
     */
    fun signOut() = replaceJob {
        when (val result = backend.logout()) {
            is BackendResult.Failed -> _state.value = failed(result.message, LoginFlow.DeviceCode)
            else -> {
                onSignedOut()
                _state.value = LoginUiState.LoggedOut
            }
        }
    }

    /**
     * The poll loop. It runs inside the current job, so everything that cancels the job
     * stops it: Cancel, back, and the ViewModel being cleared.
     */
    private suspend fun pollUntilDecided() {
        val status = backend.loginStatus()
        if (status is LoginStatus.LoggedIn) {
            _state.value = LoginUiState.LoggedIn(status.user)
            return
        }
        val code = status as? LoginStatus.AwaitingDeviceCode
            ?: run {
                _state.value = failed(reasonOf(status) ?: NO_DEVICE_CODE, LoginFlow.DeviceCode)
                return
            }
        val timing = backend.deviceLoginTiming()
        val expiresAt = clock() + timing.expiresInMs
        val shown = LoginUiState.DeviceCode(
            userCode = code.userCode,
            verificationUrl = code.url,
            expiresAtMs = expiresAt,
            polling = false,
        )
        _state.value = shown

        while (currentCoroutineContext().isActive) {
            val remaining = expiresAt - clock()
            if (remaining <= 0) {
                _state.value = LoginUiState.Expired
                return
            }
            // Never sleep past the deadline: that is what makes the expiry land on time
            // without a second timer and without waking up for nothing.
            delay(minOf(timing.pollIntervalMs, remaining))
            _state.value = shown.copy(polling = true)
            when (val polled = backend.pollDeviceLogin()) {
                is BackendResult.Failed -> {
                    _state.value = failed(polled.message, LoginFlow.DeviceCode)
                    return
                }

                else -> when (val now = backend.loginStatus()) {
                    is LoginStatus.LoggedIn -> {
                        _state.value = LoginUiState.LoggedIn(now.user)
                        return
                    }

                    is LoginStatus.Failed -> {
                        _state.value = failed(now.reason, LoginFlow.DeviceCode)
                        return
                    }

                    // Still awaiting: keep the shown code, keep waiting.
                    else -> _state.value = shown.copy(polling = false)
                }
            }
        }
    }

    private fun statusOrLoggedOut(): LoginUiState = when (val status = backend.loginStatus()) {
        is LoginStatus.LoggedIn -> LoginUiState.LoggedIn(status.user)
        else -> LoginUiState.LoggedOut
    }

    private fun signedInOr(flow: LoginFlow): LoginUiState = when (val status = backend.loginStatus()) {
        is LoginStatus.LoggedIn -> LoginUiState.LoggedIn(status.user)
        is LoginStatus.Failed -> failed(status.reason, flow)
        else -> failed(NOT_SIGNED_IN, flow)
    }

    private fun failed(message: String, flow: LoginFlow) =
        LoginUiState.Failed(message.ifBlank { UNKNOWN_FAILURE }, flow)

    private fun reasonOf(status: LoginStatus): String? = (status as? LoginStatus.Failed)?.reason

    /**
     * Replaces the running job. Every public entry point goes through here, which is the
     * whole of the double-tap safety and of "polling stops on cancel".
     */
    private fun replaceJob(block: suspend () -> Unit) {
        job?.cancel()
        job = viewModelScope.launch { block() }
    }

    private companion object {
        const val NO_DEVICE_CODE = "The sign-in service sent no code to show"
        const val NO_BROWSER_URL = "The sign-in service sent no address to open"
        const val NOT_SIGNED_IN = "That link did not finish the sign-in"
        const val UNKNOWN_FAILURE = "The sign-in failed"
    }
}
