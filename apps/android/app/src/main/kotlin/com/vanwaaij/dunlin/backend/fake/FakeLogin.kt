package com.vanwaaij.dunlin.backend.fake

import com.vanwaaij.dunlin.backend.BackendResult
import com.vanwaaij.dunlin.backend.LoginScenario
import com.vanwaaij.dunlin.domain.DeviceLoginTiming
import com.vanwaaij.dunlin.domain.LoginStatus

/**
 * The Kotlin fake's scripted sign-in: a deterministic walk through every state the login
 * screen can show, chosen by a [LoginScenario] from Settings > Developer.
 *
 * Why scripted and not simply "always signed in": the owner's phone is the only place this
 * screen can be looked at, and he has no way to make TIDAL fail on demand. Every state —
 * the code, the waiting, an expiry, a failure, no connection — has to be reachable by
 * tapping a chip, or it is never seen until it goes wrong for real.
 *
 * Pure and synchronous: no clock, no coroutine, no delay. The pacing is
 * [DeviceLoginTiming], which the caller (the login state machine) honours, so the script
 * is identical under virtual time in a test and under wall time on the phone.
 *
 * [VERIFICATION_URL] is deliberately not a TIDAL address. The fake's URL button really
 * does open a browser on the owner's phone, and sending him to TIDAL's device-link page
 * from a fake sign-in would be a lie he could act on.
 */
internal class FakeLogin(scenario: LoginScenario = LoginScenario.DEFAULT) {

    private var scenario: LoginScenario = scenario
    private var polls: Int = 0

    var status: LoginStatus = startingStatus(scenario)
        private set

    /** Settings > Developer picked another script: reset to its first state. */
    fun apply(next: LoginScenario) {
        if (next == scenario) return
        scenario = next
        polls = 0
        status = startingStatus(next)
    }

    fun timing(): DeviceLoginTiming = when (scenario) {
        LoginScenario.SlowSuccess -> DeviceLoginTiming(pollIntervalMs = SLOW_INTERVAL_MS)
        LoginScenario.Expired -> DeviceLoginTiming(
            pollIntervalMs = FAST_INTERVAL_MS,
            expiresInMs = SHORT_EXPIRY_MS,
        )

        else -> DeviceLoginTiming(pollIntervalMs = FAST_INTERVAL_MS)
    }

    fun startDeviceLogin(): BackendResult<Unit> {
        polls = 0
        if (scenario == LoginScenario.Offline) return fail(OFFLINE_MESSAGE)
        status = LoginStatus.AwaitingDeviceCode(url = VERIFICATION_URL, userCode = USER_CODE)
        return BackendResult.Ok(Unit)
    }

    /** Still awaiting is [BackendResult.Ok] with an unchanged status, as the contract says. */
    fun pollDeviceLogin(): BackendResult<Unit> {
        polls++
        return when (scenario) {
            LoginScenario.AlreadySignedIn, LoginScenario.Success -> signInAfter(SUCCESS_PENDING_POLLS)
            LoginScenario.SlowSuccess -> signInAfter(SLOW_PENDING_POLLS)
            LoginScenario.Expired -> BackendResult.Ok(Unit)
            LoginScenario.Failure ->
                if (polls >= FAILURE_AFTER_POLLS) fail(FAILURE_MESSAGE) else BackendResult.Ok(Unit)

            LoginScenario.Offline -> fail(OFFLINE_MESSAGE)
        }
    }

    fun startLogin(): BackendResult<Unit> {
        if (scenario == LoginScenario.Offline) return fail(OFFLINE_MESSAGE)
        status = LoginStatus.AwaitingBrowser(BROWSER_URL)
        return BackendResult.Ok(Unit)
    }

    fun finishLogin(redirectUrl: String): BackendResult<Unit> = when {
        scenario == LoginScenario.Offline -> fail(OFFLINE_MESSAGE)
        // The same pre-check the real session makes before any network call: a redirect
        // that carries no authorisation code can never finish a sign-in.
        !redirectUrl.contains("code=") -> fail(NO_CODE_MESSAGE)
        scenario == LoginScenario.Failure -> fail(FAILURE_MESSAGE)
        else -> signIn()
    }

    fun logout(): BackendResult<Unit> {
        // A fake that refuses to sign out would leave Settings > Account with a dead row.
        // After a sign-out the fake behaves like the plain success script, so signing back
        // in is one more tap and the owner can walk the whole loop.
        if (scenario == LoginScenario.AlreadySignedIn) scenario = LoginScenario.Success
        polls = 0
        status = LoginStatus.LoggedOut
        return BackendResult.Ok(Unit)
    }

    /**
     * Local only and never a failure: "there was nothing stored" is the ordinary answer on
     * a fresh install, and the caller decides what to show from [status] afterwards.
     */
    fun restoreSession(): BackendResult<Unit> = BackendResult.Ok(Unit)

    private fun signInAfter(pending: Int): BackendResult<Unit> =
        if (polls > pending) signIn() else BackendResult.Ok(Unit)

    private fun signIn(): BackendResult<Unit> {
        status = LoginStatus.LoggedIn(FAKE_USER)
        return BackendResult.Ok(Unit)
    }

    private fun fail(message: String): BackendResult<Unit> {
        status = LoginStatus.Failed(message)
        return BackendResult.Failed(message)
    }

    private fun startingStatus(scenario: LoginScenario): LoginStatus =
        if (scenario == LoginScenario.AlreadySignedIn) {
            LoginStatus.LoggedIn(FAKE_USER)
        } else {
            LoginStatus.LoggedOut
        }

    companion object {
        const val FAKE_USER = "Fake User"

        /** Six characters, like a real device code, and readable out loud. */
        const val USER_CODE = "DUNL1N"

        const val VERIFICATION_URL = "https://example.com/dunlin-fake-device-login"
        const val BROWSER_URL = "https://example.com/dunlin-fake-signin?code_challenge=fake"

        const val OFFLINE_MESSAGE = "No connection: could not reach the sign-in service"
        const val FAILURE_MESSAGE = "The sign-in was refused (fake scenario)"
        const val NO_CODE_MESSAGE = "That link carries no sign-in code"

        private const val SUCCESS_PENDING_POLLS = 2
        private const val SLOW_PENDING_POLLS = 6
        private const val FAILURE_AFTER_POLLS = 2

        private const val FAST_INTERVAL_MS = 1_000L
        private const val SLOW_INTERVAL_MS = 5_000L
        private const val SHORT_EXPIRY_MS = 30_000L
    }
}
