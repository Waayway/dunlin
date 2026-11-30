package com.vanwaaij.dunlin.playback

/**
 * The platform half of [PlaybackSessionLink]: starting a service and connecting a
 * `MediaController` to its session.
 *
 * An interface because neither of those two things can happen on this build host — there is
 * no Android — and the *decisions* around them (start once, never connect twice, let go when
 * idle) are the part that can break silently. `FakeSessionConnector` in the tests records
 * the calls; `Media3SessionConnector` makes them.
 */
interface SessionConnector {

    /** `ContextCompat.startForegroundService` on `PlaybackService`. */
    fun startService()

    /** Builds and awaits a `MediaController`. True when it connected. */
    suspend fun connect(): Boolean

    /** Releases the controller, if there is one. Idempotent. */
    fun release()
}
