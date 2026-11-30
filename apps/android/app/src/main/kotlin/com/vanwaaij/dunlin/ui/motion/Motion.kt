package com.vanwaaij.dunlin.ui.motion

import com.vanwaaij.dunlin.ui.nav.Routes

/**
 * How two destinations relate, which is what decides the transition between them.
 *
 * Kept separate from the transitions themselves so the rule is a pure function over two
 * route strings and can be unit-tested without Compose.
 */
enum class MotionKind { TopLevel, DrillDown, NowPlaying }

/**
 * Every duration and distance the navigation motion uses. Nothing animates for longer than
 * [MAX_DURATION_MS]: a screen change the owner called slow must never feel like one again.
 *
 * The numbers follow the Material motion durations for a phone: a *fade-through* for a
 * top-level switch (the two screens are siblings, so nothing should slide), a short
 * *forward* slide plus fade for a drill-down (which direction the user went is the point),
 * and a vertical slide for Now Playing (it comes up over everything).
 *
 * Plain Kotlin on purpose — `MotionTest` checks these numbers on the JVM.
 */
object Motion {

    /** The ceiling for any single animation in the app. */
    const val MAX_DURATION_MS = 300

    /** Fade-through: the outgoing screen leaves first, quickly. */
    const val TOP_LEVEL_EXIT_MS = 90

    /** Fade-through: the incoming screen fades in after the outgoing one has gone. */
    const val TOP_LEVEL_ENTER_MS = 150

    /** Drill-down and its symmetrical pop. */
    const val DRILL_DOWN_MS = 220

    /** How far a drill-down slides, as a fraction of the container width. */
    const val DRILL_DOWN_SLIDE_FRACTION = 0.25f

    /** Now Playing slides up over the app... */
    const val NOW_PLAYING_ENTER_MS = 250

    /** ...and goes back down slightly faster, which is what "dismiss" should feel like. */
    const val NOW_PLAYING_EXIT_MS = 200

    /**
     * One sign-in step to the next (the choices, a code, a paste box, a failure). A plain
     * cross-fade and a short one: these states replace each other in place, so a slide
     * would suggest navigation that did not happen, and a user waiting to be let into the
     * app should not be made to watch a transition.
     */
    const val LOGIN_STEP_MS = 120

    /**
     * How long a cover art image takes to fade in over its placeholder.
     *
     * Short on purpose. The gradient is already in place and already the right colour, so
     * the crossfade is there to stop the switch reading as a flicker, not to be seen: a
     * list of twenty rows each announcing itself for a quarter of a second is a list that
     * looks slow. 120 ms is about two frames at 60 Hz past the threshold where a change
     * stops looking instantaneous.
     */
    const val CROSSFADE_MS = 120

    /**
     * How long the shell waits before it draws anything for `Checking`. A stored session is
     * read from disk in a few milliseconds, and a spinner that appears and vanishes inside
     * one frame reads as a flash of breakage; below this, the splash stays and nothing moves.
     */
    const val LOGIN_CHECKING_SPINNER_DELAY_MS = 250

    /** Every animation duration in the app, for the test that none of them is long. */
    val durationsMs: List<Int> = listOf(
        TOP_LEVEL_EXIT_MS,
        TOP_LEVEL_ENTER_MS,
        DRILL_DOWN_MS,
        NOW_PLAYING_ENTER_MS,
        NOW_PLAYING_EXIT_MS,
        LOGIN_STEP_MS,
        CROSSFADE_MS,
    )

    /** A fade-through is sequential, so its total is what the user waits for. */
    const val TOP_LEVEL_TOTAL_MS = TOP_LEVEL_EXIT_MS + TOP_LEVEL_ENTER_MS

    /**
     * Which motion to use between [from] and [to].
     *
     * Now Playing wins over everything, because it is the one destination that comes from
     * the player surface rather than from the navigation bar. Two destinations that both
     * sit in the bottom bar / rail are siblings and fade through. Anything else is a
     * drill-down: album, artist, playlist and the queue.
     */
    fun kindFor(from: String?, to: String?): MotionKind = when {
        from == Routes.NOW_PLAYING || to == Routes.NOW_PLAYING -> MotionKind.NowPlaying
        from in Routes.topLevel && to in Routes.topLevel -> MotionKind.TopLevel
        else -> MotionKind.DrillDown
    }
}
