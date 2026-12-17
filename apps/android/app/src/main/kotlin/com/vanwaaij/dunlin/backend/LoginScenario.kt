package com.vanwaaij.dunlin.backend

/**
 * Which scripted sign-in the Kotlin fake plays, so every state of the login screen can be
 * reached on the owner's phone with no TIDAL account, no network and no Rust.
 *
 * Settings > Developer offers the list in a debug build only (the same gate as the backend
 * switch, [com.vanwaaij.dunlin.perf.showDeveloperTools]); any other build is always
 * [AlreadySignedIn]. Choosing one takes effect immediately: the fake's session resets, so
 * the app drops to the login screen and the chosen script runs from the start.
 *
 * It lives in `backend` and not in `backend.fake` because the Settings screen has to be
 * able to name it, and no screen may import from `backend.fake` (see [Backend]).
 */
enum class LoginScenario(val id: String, val label: String, val summary: String) {
    AlreadySignedIn(
        id = "signed-in",
        label = "Signed in",
        summary = "The default: the fake has a session, so the app opens on Home.",
    ),
    Success(
        id = "success",
        label = "Device code succeeds",
        summary = "Logged out, a code, two pending polls, then signed in.",
    ),
    SlowSuccess(
        id = "slow",
        label = "Slow device code",
        summary = "The same, with a 5 s poll interval and six pending polls.",
    ),
    Expired(
        id = "expired",
        label = "Code expires",
        summary = "The code is never approved and dies after 30 s.",
    ),
    Failure(
        id = "failure",
        label = "Sign-in fails",
        summary = "The second poll comes back with an error and a retry.",
    ),
    Offline(
        id = "offline",
        label = "Offline",
        summary = "Asking for a code fails outright, as it does with no connection.",
    ),
    ;

    companion object {
        val DEFAULT = AlreadySignedIn

        fun of(id: String?): LoginScenario = entries.firstOrNull { it.id == id } ?: DEFAULT
    }
}
