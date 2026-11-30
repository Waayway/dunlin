package com.vanwaaij.dunlin.backend.fake

import com.vanwaaij.dunlin.backend.BackendResult
import com.vanwaaij.dunlin.backend.LoginScenario
import com.vanwaaij.dunlin.domain.LoginStatus
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The fake's scripted sign-in, through the `Backend` seam the UI uses. These are the states
 * the owner can reach on his phone from Settings > Developer, so each scenario is pinned
 * here: if a script stops reaching its state, a screen stops being reviewable.
 */
class FakeLoginTest {

    @Test
    fun `the default fake is signed in so the whole app is walkable`() = runTest {
        val backend = FakeBackend()
        assertEquals(LoginStatus.LoggedIn("Fake User"), backend.loginStatus())
    }

    @Test
    fun `every scenario but the default starts logged out`() {
        LoginScenario.entries.filter { it != LoginScenario.AlreadySignedIn }.forEach { scenario ->
            assertEquals(
                "scenario $scenario",
                LoginStatus.LoggedOut,
                FakeBackend(loginScenario = scenario).loginStatus(),
            )
        }
    }

    @Test
    fun `the success script is logged out, a six-character code, two pending polls, signed in`() = runTest {
        val backend = FakeBackend(loginScenario = LoginScenario.Success)
        assertEquals(LoginStatus.LoggedOut, backend.loginStatus())

        assertTrue(backend.startDeviceLogin() is BackendResult.Ok)
        val code = backend.loginStatus() as LoginStatus.AwaitingDeviceCode
        assertEquals(6, code.userCode.length)
        assertTrue(code.url.startsWith("https://"))

        // Still awaiting is Ok, not a failure — that is the Backend contract.
        assertTrue(backend.pollDeviceLogin() is BackendResult.Ok)
        assertTrue(backend.loginStatus() is LoginStatus.AwaitingDeviceCode)
        assertTrue(backend.pollDeviceLogin() is BackendResult.Ok)
        assertTrue(backend.loginStatus() is LoginStatus.AwaitingDeviceCode)

        assertTrue(backend.pollDeviceLogin() is BackendResult.Ok)
        assertEquals(LoginStatus.LoggedIn("Fake User"), backend.loginStatus())
    }

    @Test
    fun `the slow script keeps the same code but asks for a wider interval`() = runTest {
        val fast = FakeBackend(loginScenario = LoginScenario.Success)
        val slow = FakeBackend(loginScenario = LoginScenario.SlowSuccess)
        assertTrue(slow.deviceLoginTiming().pollIntervalMs > fast.deviceLoginTiming().pollIntervalMs)
    }

    @Test
    fun `the expiry script never signs in and gives a short deadline`() = runTest {
        val backend = FakeBackend(loginScenario = LoginScenario.Expired)
        backend.startDeviceLogin()
        repeat(50) { backend.pollDeviceLogin() }
        assertTrue(backend.loginStatus() is LoginStatus.AwaitingDeviceCode)
        assertTrue(backend.deviceLoginTiming().expiresInMs < 60_000)
    }

    @Test
    fun `the failure script fails a poll with a message`() = runTest {
        val backend = FakeBackend(loginScenario = LoginScenario.Failure)
        backend.startDeviceLogin()
        backend.pollDeviceLogin()
        val failed = backend.pollDeviceLogin()
        assertTrue(failed is BackendResult.Failed)
        assertTrue((failed as BackendResult.Failed).message.isNotBlank())
        assertTrue(backend.loginStatus() is LoginStatus.Failed)
    }

    @Test
    fun `the offline script fails before a code exists`() = runTest {
        val backend = FakeBackend(loginScenario = LoginScenario.Offline)
        assertTrue(backend.startDeviceLogin() is BackendResult.Failed)
        assertTrue(backend.loginStatus() is LoginStatus.Failed)
    }

    @Test
    fun `the hi-res flow refuses a link with no code before any work`() = runTest {
        val backend = FakeBackend(loginScenario = LoginScenario.Success)
        backend.startLogin()
        assertTrue(backend.loginStatus() is LoginStatus.AwaitingBrowser)
        assertTrue(backend.finishLogin("https://tidal.com/android/login/auth") is BackendResult.Failed)
        assertTrue(backend.finishLogin("https://tidal.com/android/login/auth?code=x") is BackendResult.Ok)
        assertEquals(LoginStatus.LoggedIn("Fake User"), backend.loginStatus())
    }

    @Test
    fun `signing out of the fake works and leaves a signable-in session`() = runTest {
        val backend = FakeBackend()
        assertTrue(backend.logout() is BackendResult.Ok)
        assertEquals(LoginStatus.LoggedOut, backend.loginStatus())

        backend.startDeviceLogin()
        repeat(3) { backend.pollDeviceLogin() }
        assertEquals(LoginStatus.LoggedIn("Fake User"), backend.loginStatus())
    }

    @Test
    fun `picking another scenario resets the session there and then`() = runTest {
        val backend = FakeBackend()
        assertTrue(backend.loginStatus() is LoginStatus.LoggedIn)

        backend.applyLoginScenario(LoginScenario.Expired)
        assertEquals(LoginStatus.LoggedOut, backend.loginStatus())

        backend.applyLoginScenario(LoginScenario.AlreadySignedIn)
        assertEquals(LoginStatus.LoggedIn("Fake User"), backend.loginStatus())
    }
}
