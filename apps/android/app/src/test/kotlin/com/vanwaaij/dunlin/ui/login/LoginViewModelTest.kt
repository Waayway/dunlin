package com.vanwaaij.dunlin.ui.login

import com.vanwaaij.dunlin.backend.LoginScenario
import com.vanwaaij.dunlin.backend.fake.FakeBackend
import com.vanwaaij.dunlin.domain.DeviceLoginTiming
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

/**
 * The login state machine, in virtual time. Every test here is a row of the table in
 * [LoginUiState]'s documentation; nothing touches the network, a display or a real clock.
 *
 * `Dispatchers.setMain(StandardTestDispatcher(testScheduler))` is what puts `viewModelScope`
 * on the test's scheduler, so the five-minute expiry of a device code is one
 * `advanceTimeBy` and the suite stays instant.
 */
@OptIn(ExperimentalCoroutinesApi::class)
class LoginViewModelTest {

    private val dispatcher = StandardTestDispatcher()
    private val scheduler = dispatcher.scheduler

    @Before
    fun installMainDispatcher() {
        Dispatchers.setMain(dispatcher)
    }

    @After
    fun removeMainDispatcher() {
        Dispatchers.resetMain()
    }

    /** The clock the ViewModel sees is the scheduler's, so expiry is deterministic. */
    private fun viewModel(
        backend: FakeBackend,
        onSignedOut: suspend () -> Unit = {},
    ) = LoginViewModel(
        backend = backend,
        onSignedOut = onSignedOut,
        clock = { scheduler.currentTime },
    )

    @Test
    fun `a stored session is restored and the shell is shown`() = runTest(dispatcher) {
        val model = viewModel(FakeBackend(loginScenario = LoginScenario.AlreadySignedIn))

        assertEquals(LoginUiState.Checking, model.state.value)
        advanceUntilIdle()

        assertEquals(LoginUiState.LoggedIn("Fake User"), model.state.value)
    }

    @Test
    fun `no stored session lands on the sign-in choices, not on an error`() = runTest(dispatcher) {
        val model = viewModel(FakeBackend(loginScenario = LoginScenario.Success))

        advanceUntilIdle()

        assertEquals(LoginUiState.LoggedOut, model.state.value)
    }

    @Test
    fun `the device code is shown, polled and ends signed in`() = runTest(dispatcher) {
        val backend = FakeBackend(loginScenario = LoginScenario.Success)
        val model = viewModel(backend)
        advanceUntilIdle()

        // runCurrent, not advanceUntilIdle: idle means "past every delay", which would run
        // the whole poll loop and skip the state under test.
        model.startDeviceLogin()
        runCurrent()

        val shown = model.state.value as LoginUiState.DeviceCode
        assertEquals("DUNL1N", shown.userCode)
        assertEquals(6, shown.userCode.length)
        assertTrue(shown.verificationUrl.startsWith("https://"))
        assertFalse(shown.polling)

        // Two pending polls, then signed in. The interval is the backend's, not the screen's.
        val interval = backend.deviceLoginTiming().pollIntervalMs
        advanceTimeBy(interval * 2 + 1)
        assertTrue("still awaiting after two polls", model.state.value is LoginUiState.DeviceCode)

        advanceTimeBy(interval + 1)
        assertEquals(LoginUiState.LoggedIn("Fake User"), model.state.value)
    }

    @Test
    fun `the countdown deadline is the backend's expiry, not a screen constant`() = runTest(dispatcher) {
        val backend = FakeBackend(loginScenario = LoginScenario.Expired)
        val model = viewModel(backend)
        advanceUntilIdle()

        model.startDeviceLogin()
        runCurrent()

        val shown = model.state.value as LoginUiState.DeviceCode
        assertEquals(
            scheduler.currentTime + backend.deviceLoginTiming().expiresInMs,
            shown.expiresAtMs,
        )
    }

    @Test
    fun `a code that is never approved expires and stops polling`() = runTest(dispatcher) {
        val backend = FakeBackend(loginScenario = LoginScenario.Expired)
        val model = viewModel(backend)
        advanceUntilIdle()

        model.startDeviceLogin()
        advanceTimeBy(backend.deviceLoginTiming().expiresInMs + 1)

        assertEquals(LoginUiState.Expired, model.state.value)

        // And it is really over: no further tick changes anything.
        advanceTimeBy(DeviceLoginTiming.DEFAULT_EXPIRES_IN_MS)
        assertEquals(LoginUiState.Expired, model.state.value)
    }

    @Test
    fun `cancel mid-poll returns to the choices and the loop stops`() = runTest(dispatcher) {
        val backend = FakeBackend(loginScenario = LoginScenario.SlowSuccess)
        val model = viewModel(backend)
        advanceUntilIdle()

        model.startDeviceLogin()
        advanceTimeBy(backend.deviceLoginTiming().pollIntervalMs + 1)
        assertTrue(model.state.value is LoginUiState.DeviceCode)

        model.cancel()
        advanceUntilIdle()
        assertEquals(LoginUiState.LoggedOut, model.state.value)

        // Long past the point where the script would have signed in: the job is gone.
        advanceTimeBy(backend.deviceLoginTiming().pollIntervalMs * 20)
        assertEquals(LoginUiState.LoggedOut, model.state.value)
    }

    @Test
    fun `a failing poll becomes a visible failure with a retry that works`() = runTest(dispatcher) {
        val backend = FakeBackend(loginScenario = LoginScenario.Failure)
        val model = viewModel(backend)
        advanceUntilIdle()

        model.startDeviceLogin()
        advanceTimeBy(backend.deviceLoginTiming().pollIntervalMs * 3 + 1)

        val failed = model.state.value as LoginUiState.Failed
        assertEquals(LoginFlow.DeviceCode, failed.retry)
        assertTrue(failed.message.isNotBlank())

        // The retry restarts the same flow: a fresh code, no stack trace, no crash.
        model.retry(failed.retry)
        runCurrent()
        assertTrue(model.state.value is LoginUiState.DeviceCode)
    }

    @Test
    fun `no connection fails before a code is ever shown`() = runTest(dispatcher) {
        val model = viewModel(FakeBackend(loginScenario = LoginScenario.Offline))
        advanceUntilIdle()

        model.startDeviceLogin()
        advanceUntilIdle()

        val failed = model.state.value as LoginUiState.Failed
        assertEquals(LoginFlow.DeviceCode, failed.retry)
    }

    @Test
    fun `double-tapping sign in does not start a second poll loop`() = runTest(dispatcher) {
        val backend = FakeBackend(loginScenario = LoginScenario.Success)
        val model = viewModel(backend)
        advanceUntilIdle()

        model.startDeviceLogin()
        model.startDeviceLogin()
        model.startDeviceLogin()
        runCurrent()

        // Three taps, one loop: the script needs exactly three polls to sign in, so a
        // second loop would have signed in after one and a half intervals, not three.
        val interval = backend.deviceLoginTiming().pollIntervalMs
        advanceTimeBy(interval * 2 + 1)
        assertTrue(model.state.value is LoginUiState.DeviceCode)
        advanceTimeBy(interval + 1)
        assertEquals(LoginUiState.LoggedIn("Fake User"), model.state.value)
    }

    @Test
    fun `the hi-res flow asks for a paste and a good link signs in`() = runTest(dispatcher) {
        val model = viewModel(FakeBackend(loginScenario = LoginScenario.Success))
        advanceUntilIdle()

        model.startPkceLogin()
        advanceUntilIdle()

        val waiting = model.state.value as LoginUiState.PkceAwaitingPaste
        assertTrue(waiting.url.startsWith("https://"))

        model.submitRedirectLink("https://tidal.com/android/login/auth?code=abc123&state=x")
        advanceUntilIdle()
        assertEquals(LoginUiState.LoggedIn("Fake User"), model.state.value)
    }

    @Test
    fun `a paste with no code never reaches the backend`() = runTest(dispatcher) {
        val model = viewModel(FakeBackend(loginScenario = LoginScenario.Success))
        advanceUntilIdle()
        model.startPkceLogin()
        advanceUntilIdle()

        // Rejected locally and synchronously: no coroutine has to run for this to be true.
        model.submitRedirectLink("not a link at all")

        val failed = model.state.value as LoginUiState.Failed
        assertEquals(RedirectLink.NOT_A_LINK, failed.message)
        assertEquals(LoginFlow.Pkce, failed.retry)
    }

    @Test
    fun `signing out clears the listening state and returns to the login screen`() = runTest(dispatcher) {
        var cleared = 0
        val model = viewModel(
            FakeBackend(loginScenario = LoginScenario.AlreadySignedIn),
            onSignedOut = { cleared++ },
        )
        advanceUntilIdle()
        assertTrue(model.state.value is LoginUiState.LoggedIn)

        model.signOut()
        advanceUntilIdle()

        assertEquals(LoginUiState.LoggedOut, model.state.value)
        assertEquals(1, cleared)
    }

    @Test
    fun `process re-creation re-reads the stored session rather than the last screen`() = runTest(dispatcher) {
        // One backend, two ViewModels: the second is what the system builds after the
        // process was killed, and it must get to the shell without any user action.
        val backend = FakeBackend(loginScenario = LoginScenario.Success)
        val first = viewModel(backend)
        advanceUntilIdle()
        first.startDeviceLogin()
        advanceTimeBy(backend.deviceLoginTiming().pollIntervalMs * 3 + 1)
        assertTrue(first.state.value is LoginUiState.LoggedIn)

        val recreated = viewModel(backend)
        assertEquals(LoginUiState.Checking, recreated.state.value)
        advanceUntilIdle()
        assertEquals(LoginUiState.LoggedIn("Fake User"), recreated.state.value)
    }

    @Test
    fun `back on an in-progress flow is cancellable, back on the choices is not`() {
        assertTrue(LoginUiState.DeviceCode("DUNL1N", "https://x", 0, false).canCancel)
        assertTrue(LoginUiState.PkceAwaitingPaste("https://x").canCancel)
        assertTrue(LoginUiState.Waiting.canCancel)
        assertTrue(LoginUiState.Verifying.canCancel)
        assertFalse(LoginUiState.LoggedOut.canCancel)
        assertFalse(LoginUiState.Expired.canCancel)
        assertFalse(LoginUiState.Failed("why", LoginFlow.DeviceCode).canCancel)
    }
}
