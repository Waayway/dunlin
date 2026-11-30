package com.vanwaaij.dunlin.ui.motion

import androidx.compose.animation.AnimatedContentTransitionScope
import androidx.compose.animation.EnterTransition
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.ui.unit.IntOffset
import androidx.navigation.NavBackStackEntry

/** The receiver Navigation Compose hands the four `NavHost` transition lambdas. */
typealias NavTransitionScope = AnimatedContentTransitionScope<NavBackStackEntry>

/**
 * The four transitions `DunlinNavHost` passes to `NavHost`, one per direction. Without
 * them Navigation Compose uses its own default — a 700 ms cross-fade — which is what made
 * every screen change feel slow.
 *
 * All four read the same [Motion] numbers and pick with [Motion.kindFor], so a top-level
 * switch, a drill-down and Now Playing cannot drift apart, and the pop is the mirror of
 * the push.
 *
 * These are ordinary `tween`s, so they run on Compose's animation clock and are scaled by
 * `MotionDurationScale` — which Compose fills in from the system's animator duration scale.
 * "Remove animations" in the system settings therefore turns these off for free, and that
 * is exactly why nothing here reaches for its own clock.
 */
fun NavTransitionScope.dunlinEnter(): EnterTransition = when (kind()) {
    MotionKind.TopLevel -> fadeThroughIn()
    MotionKind.DrillDown -> slideForwardIn()
    MotionKind.NowPlaying -> slideUpIn()
}

fun NavTransitionScope.dunlinExit(): ExitTransition = when (kind()) {
    MotionKind.TopLevel -> fadeThroughOut()
    MotionKind.DrillDown -> slideForwardOut()
    // The screen Now Playing covers only fades: two things sliding at once reads as a mess.
    MotionKind.NowPlaying -> fadeOut(tween(Motion.NOW_PLAYING_ENTER_MS, easing = LinearEasing))
}

/** Pop (including a predictive-back gesture): the mirror image of the push. */
fun NavTransitionScope.dunlinPopEnter(): EnterTransition = when (kind()) {
    MotionKind.TopLevel -> fadeThroughIn()
    MotionKind.DrillDown -> slideBackIn()
    MotionKind.NowPlaying -> fadeIn(tween(Motion.NOW_PLAYING_EXIT_MS, easing = LinearEasing))
}

fun NavTransitionScope.dunlinPopExit(): ExitTransition = when (kind()) {
    MotionKind.TopLevel -> fadeThroughOut()
    MotionKind.DrillDown -> slideBackOut()
    MotionKind.NowPlaying -> slideDownOut()
}

private fun NavTransitionScope.kind(): MotionKind =
    Motion.kindFor(initialState.destination.route, targetState.destination.route)

// ---- fade-through: siblings in the bottom bar / rail, no slide ----

private fun fadeThroughIn(): EnterTransition = fadeIn(
    tween(
        durationMillis = Motion.TOP_LEVEL_ENTER_MS,
        delayMillis = Motion.TOP_LEVEL_EXIT_MS,
        easing = LinearEasing,
    ),
)

private fun fadeThroughOut(): ExitTransition =
    fadeOut(tween(Motion.TOP_LEVEL_EXIT_MS, easing = LinearEasing))

// ---- drill-down: a quarter-width slide from the end, plus a fade ----

private fun slideSpec() = tween<IntOffset>(Motion.DRILL_DOWN_MS, easing = FastOutSlowInEasing)

private fun fadeSpec() = tween<Float>(Motion.DRILL_DOWN_MS, easing = FastOutSlowInEasing)

private fun quarter(fullSlide: Int): Int = (fullSlide * Motion.DRILL_DOWN_SLIDE_FRACTION).toInt()

private fun NavTransitionScope.slideForwardIn(): EnterTransition =
    slideIntoContainer(
        towards = AnimatedContentTransitionScope.SlideDirection.Start,
        animationSpec = slideSpec(),
        initialOffset = ::quarter,
    ) + fadeIn(fadeSpec())

private fun NavTransitionScope.slideForwardOut(): ExitTransition =
    slideOutOfContainer(
        towards = AnimatedContentTransitionScope.SlideDirection.Start,
        animationSpec = slideSpec(),
        targetOffset = ::quarter,
    ) + fadeOut(fadeSpec())

private fun NavTransitionScope.slideBackIn(): EnterTransition =
    slideIntoContainer(
        towards = AnimatedContentTransitionScope.SlideDirection.End,
        animationSpec = slideSpec(),
        initialOffset = ::quarter,
    ) + fadeIn(fadeSpec())

private fun NavTransitionScope.slideBackOut(): ExitTransition =
    slideOutOfContainer(
        towards = AnimatedContentTransitionScope.SlideDirection.End,
        animationSpec = slideSpec(),
        targetOffset = ::quarter,
    ) + fadeOut(fadeSpec())

// ---- Now Playing: up over the app, back down on dismiss ----

private fun NavTransitionScope.slideUpIn(): EnterTransition =
    slideIntoContainer(
        towards = AnimatedContentTransitionScope.SlideDirection.Up,
        animationSpec = tween(Motion.NOW_PLAYING_ENTER_MS, easing = FastOutSlowInEasing),
    ) + fadeIn(tween(Motion.NOW_PLAYING_ENTER_MS, easing = LinearEasing))

private fun NavTransitionScope.slideDownOut(): ExitTransition =
    slideOutOfContainer(
        towards = AnimatedContentTransitionScope.SlideDirection.Down,
        animationSpec = tween(Motion.NOW_PLAYING_EXIT_MS, easing = FastOutSlowInEasing),
    ) + fadeOut(tween(Motion.NOW_PLAYING_EXIT_MS, easing = LinearEasing))
