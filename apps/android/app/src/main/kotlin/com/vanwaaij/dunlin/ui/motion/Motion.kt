package com.vanwaaij.dunlin.ui.motion

import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.LinearOutSlowInEasing
import androidx.compose.animation.core.SpringSpec
import androidx.compose.animation.core.TweenSpec
import androidx.compose.animation.core.spring as springOf
import androidx.compose.animation.core.tween as tweenOf
import com.vanwaaij.dunlin.ui.nav.Routes

/**
 * How two destinations relate, which is what decides the transition between them.
 *
 * Kept separate from the transitions themselves so the rule is a pure function over two
 * route strings and can be unit-tested without Compose.
 */
enum class MotionKind { TopLevel, DrillDown, NowPlaying }

/**
 * Every animation in this app, as a named spec. **The four principles, which the rest of
 * `ui/` is written to keep:**
 *
 * **1. Fast.** Interaction feedback settles inside [FEEDBACK_MAX_MS] (150 ms) and no
 * transition runs longer than [MAX_DURATION_MS] (300 ms). Ambient loops ([Loop]) are slow
 * and cheap. The owner's complaint was that transitions were slow; the ceiling is the
 * answer, and `MotionSpecTest` measures every spring and tween against it rather than
 * trusting the numbers to look small.
 *
 * **2. Never at the cost of smoothness.** An animated value is read only inside a
 * `graphicsLayer` / `drawBehind` / `Modifier.offset { }` lambda, or in a leaf composable
 * whose whole body is one icon. No screen-level composable reads a frame value, so no
 * screen recomposes per frame. (That is why [Spring] and [Tween] are specs rather than
 * ready-made `animate*AsState` helpers: the call site decides where the read happens.)
 *
 * **3. "Remove animations" is respected, twice over.** Every spec here is an ordinary
 * Compose spec, so Compose scales it by `MotionDurationScale`, which the platform fills in
 * from the system animator duration scale — a phone with animations off runs none of this.
 * On top of that, the app's own "Reduce motion" switch ([LocalReduceMotion]) turns springs
 * and loops into [Tween.instant], and [ambientMotionAllowed] stops every loop when the
 * scale is 0, when the app is not resumed, or when the composable leaves the screen.
 *
 * **4. No magic numbers in screens.** Every duration, scale and spring the app animates is
 * named here. A screen that wants a new one adds it here first, where the test can see it.
 *
 * The navigation constants below are phase 9b's and unchanged: they are what replaced
 * Navigation Compose's 700 ms default cross-fade.
 */
object Motion {

    /** The ceiling for any single transition in the app. */
    const val MAX_DURATION_MS = 300

    /** The ceiling for feedback on a touch: a press, a toggle, a tint. */
    const val FEEDBACK_MAX_MS = 150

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

    /** Play to pause and back: a rotate-crossfade, which is one spec and no icon path. */
    const val MORPH_MS = 180

    /** How far the outgoing glyph turns while it fades, in degrees. */
    const val MORPH_ROTATION_DEG = 90f

    /** A skeleton giving way to the real rows. Short: the content is the point. */
    const val SKELETON_FADE_MS = 120

    /** Every transition duration in the app, for the test that none of them is long. */
    val durationsMs: List<Int> = listOf(
        TOP_LEVEL_EXIT_MS,
        TOP_LEVEL_ENTER_MS,
        DRILL_DOWN_MS,
        NOW_PLAYING_ENTER_MS,
        NOW_PLAYING_EXIT_MS,
        LOGIN_STEP_MS,
        CROSSFADE_MS,
        MORPH_MS,
        SKELETON_FADE_MS,
    )

    /** A fade-through is sequential, so its total is what the user waits for. */
    const val TOP_LEVEL_TOTAL_MS = TOP_LEVEL_EXIT_MS + TOP_LEVEL_ENTER_MS

    /** How far a surface scales while it is held, popped or parked. */
    object Scale {
        /** A row or a control: enough to feel, not enough to shift the text under a thumb. */
        const val PRESS = 0.94f

        /** A card, which is bigger, so the same 6 % would read as a jump. */
        const val CARD_PRESS = 0.97f

        /** The heart's pop when a like lands. */
        const val HEART_POP = 1.25f

        /** How far the ring burst grows past the heart, as a multiple of its radius. */
        const val HEART_RING = 2.2f

        /** Now Playing's cover while paused — Apple Music's "the record stopped". */
        const val PAUSED_COVER = 0.92f

        /** The seek thumb while it is held. */
        const val SEEK_THUMB = 1.6f

        /** The lyric line being sung, against the ones that are not. */
        const val LYRIC_ACTIVE = 1.08f

        /** How far the lines that are not being sung are dimmed. */
        const val LYRIC_DIM = 0.55f
    }

    /**
     * The springs. A spring is the right shape for anything a finger started, because its
     * duration follows the distance; `MotionSpecTest` asserts each one's *settling* time,
     * which is the number the owner actually waits for.
     */
    object Spring {
        /** Pressing down: critically damped, so nothing wobbles under the finger. */
        val press: SpringSpec<Float> = springOf(dampingRatio = 1f, stiffness = 2000f)

        /** Letting go: a light overshoot, which is what reads as springy rather than slow. */
        val release: SpringSpec<Float> = springOf(dampingRatio = 0.62f, stiffness = 1400f)

        /** A pop meant to be noticed once: the heart, the queue badge's count. */
        val pop: SpringSpec<Float> = springOf(dampingRatio = 0.5f, stiffness = 2600f)

        /** A value settling to a new resting place: the paused cover, the seek thumb. */
        val settle: SpringSpec<Float> = springOf(dampingRatio = 0.85f, stiffness = 900f)

        /**
         * The drag sheet finding its anchor after a flick. No overshoot (it has edges), a
         * half-pixel visibility threshold (it animates an offset in pixels, not a 0..1
         * fraction, so the default 0.01 would keep it "running" for a tenth of a second
         * after it had visibly stopped) and stiff enough that a whole-screen travel still
         * lands inside [MAX_DURATION_MS] — which is what `MotionSpecTest` asserts.
         */
        val sheet: SpringSpec<Float> =
            springOf(dampingRatio = 1f, stiffness = 1400f, visibilityThreshold = 0.5f)
    }

    /** The tweens, for everything a finger did not start. */
    object Tween {
        /** How long a tint or an alpha takes to answer a tap. */
        const val FEEDBACK_MS = FEEDBACK_MAX_MS - 30

        /** One frame at 60 Hz: what "Reduce motion" turns every spec into. */
        const val INSTANT_MS = 16

        /** A tint or an alpha answering a tap. */
        val feedback: TweenSpec<Float> = tweenOf(FEEDBACK_MS, easing = LinearOutSlowInEasing)

        /**
         * [feedback]'s timing for a value that is not a `Float` — a `Color`, a `Dp` — since
         * a `TweenSpec` is typed and `animateColorAsState` wants its own.
         */
        fun <T> feedbackOf(): TweenSpec<T> = tweenOf(FEEDBACK_MS, easing = LinearOutSlowInEasing)

        /** [instant]'s timing, for the same reason. */
        fun <T> instantOf(): TweenSpec<T> = tweenOf(INSTANT_MS, easing = LinearEasing)

        /** The play/pause rotate-crossfade. */
        val morph: TweenSpec<Float> = tweenOf(MORPH_MS, easing = FastOutSlowInEasing)

        /** Cover art, a skeleton giving way to content, a gradient changing track. */
        val crossfade: TweenSpec<Float> = tweenOf(CROSSFADE_MS, easing = LinearEasing)

        /** The ring burst behind the heart, and the sleep timer's draining ring. */
        val burst: TweenSpec<Float> = tweenOf(MAX_DURATION_MS - 80, easing = LinearOutSlowInEasing)

        /** A list item arriving on the first screenful. */
        val stagger: TweenSpec<Float> = tweenOf(Stagger.ITEM_MS, easing = LinearOutSlowInEasing)

        /**
         * What every spec above becomes when "Reduce motion" is on: one frame at 60 Hz, so
         * the value still *animates* (no call site has to branch on a nullable spec) but
         * nobody can see that it did.
         */
        val instant: TweenSpec<Float> = tweenOf(INSTANT_MS, easing = LinearEasing)
    }

    /**
     * Ambient loops: the only animations here that nobody asked for, so they are the slow,
     * cheap ones, they all draw inside `drawBehind`, and every one of them is gated on
     * [ambientMotionAllowed].
     */
    object Loop {
        /** One full cycle of the three equalizer bars on the playing row. */
        const val EQUALIZER_MS = 900

        /** How long the shimmer takes to cross a skeleton once. */
        const val SHIMMER_MS = 1200

        /** The empty-state illustration's breath. Slow enough to be ignorable. */
        const val BREATHE_MS = 4000

        /** Every loop period, for the test that an ambient loop is never a fast one. */
        val periodsMs: List<Int> = listOf(EQUALIZER_MS, SHIMMER_MS, BREATHE_MS)
    }

    /**
     * How many rows at the top of a first-ever list load slide in, and by how much.
     *
     * Only the first screenful, and only on first composition: a stagger that runs again on
     * every scroll is the thing that makes a list feel slow instead of alive.
     */
    object Stagger {
        /** How many rows at the top of the list arrive one after another. */
        const val ROWS = 8

        /** The delay between one row and the next. */
        const val STEP_MS = 18

        /** How long one row takes to arrive. */
        const val ITEM_MS = 160

        /** How far a row slides up, as a fraction of its own height. */
        const val SLIDE_FRACTION = 0.35f

        /**
         * When the last of the [ROWS] has finished — the number that has to stay under
         * [MAX_DURATION_MS], because it is what the user waits for before the list is
         * still. A stagger that takes longer than a screen transition is a stagger that
         * makes the app feel slower, which is the opposite of the point.
         */
        const val TOTAL_MS = (ROWS - 1) * STEP_MS + ITEM_MS
    }

    /**
     * The mini-player-to-Now-Playing drag, and Now Playing's drag back down
     * (`ui/player/PlayerDrag.kt`). Distances are in dp and velocities in dp per second, so
     * the gesture feels the same on a 420 dpi phone as on a 160 dpi tablet.
     */
    object Sheet {
        /** How far the mini player can be lifted; past [OPEN_FRACTION] of it, it opens. */
        const val OPEN_DISTANCE_DP = 72f

        /** How much of the lift a slow drag has to cover to open Now Playing. */
        const val OPEN_FRACTION = 0.5f

        /** How much of the screen a slow drag has to cover to dismiss Now Playing. */
        const val DISMISS_FRACTION = 0.25f

        /** Past this, a drag commits however far it got — a flick is an intention. */
        const val FLICK_VELOCITY_DP_S = 450f

        /**
         * The mini player moves this fraction of the finger's distance. Resistance, so a
         * 300-pixel drag does not throw a 64 dp strip into the top bar, and so the strip
         * reads as attached to something.
         */
        const val LIFT_RESISTANCE = 0.4f

        /** How much of the screen Now Playing has to travel to reach [DIM_MAX]. */
        const val DIM_OVER = 0.6f

        /** How far Now Playing dims while it is being dragged away. */
        const val DIM_MAX = 0.4f
    }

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
