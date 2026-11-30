package com.vanwaaij.dunlin.domain

/**
 * How a device-code sign-in is paced: how long to wait between two
 * [com.vanwaaij.dunlin.backend.Backend.pollDeviceLogin] calls, and how long the code the
 * user is typing stays valid.
 *
 * It sits on the `Backend` seam rather than in the login screen because these are the
 * server's numbers, not a design choice: the OAuth device flow sends `interval` and
 * `expires_in` with the device code, and polling faster than `interval` is what gets a
 * client rate-limited. The login screen must not invent either value.
 */
data class DeviceLoginTiming(
    val pollIntervalMs: Long = DEFAULT_POLL_INTERVAL_MS,
    val expiresInMs: Long = DEFAULT_EXPIRES_IN_MS,
) {
    companion object {
        /** The OAuth device-flow default when the server names no interval (RFC 8628 §3.5). */
        const val DEFAULT_POLL_INTERVAL_MS = 5_000L

        /** Five minutes, which is what TIDAL's device link gives. */
        const val DEFAULT_EXPIRES_IN_MS = 300_000L
    }
}
