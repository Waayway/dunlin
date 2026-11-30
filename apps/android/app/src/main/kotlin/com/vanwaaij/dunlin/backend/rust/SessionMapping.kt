package com.vanwaaij.dunlin.backend.rust

import com.vanwaaij.dunlin.domain.LoginStatus
import uniffi.dunlin_ffi.LoginStatus as FfiLoginStatus

/** The sign-in state, Rust → Kotlin. */
internal object SessionMapping {

    fun loginStatus(status: FfiLoginStatus): LoginStatus = when (status) {
        FfiLoginStatus.LoggedOut -> LoginStatus.LoggedOut
        is FfiLoginStatus.AwaitingBrowser -> LoginStatus.AwaitingBrowser(status.url)
        is FfiLoginStatus.AwaitingDeviceCode ->
            LoginStatus.AwaitingDeviceCode(url = status.url, userCode = status.userCode)

        is FfiLoginStatus.LoggedIn -> LoginStatus.LoggedIn(status.user)
        is FfiLoginStatus.Failed -> LoginStatus.Failed(status.reason)
    }
}
