package com.vanwaaij.dunlin.ui.motion

import androidx.compose.animation.core.AnimationVector1D
import androidx.compose.animation.core.FiniteAnimationSpec
import androidx.compose.animation.core.VectorConverter
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The specs in [Motion], measured rather than eyeballed.
 *
 * A spring has no `durationMillis` to read off, which is exactly why a spring is easy to
 * get wrong: a soft one can ring for most of a second while its numbers look innocent. So
 * every spring here is vectorized and asked how long it takes to settle over the distance
 * it is actually used for, and held to the ceiling in [Motion]'s principle 1. It is pure
 * arithmetic — `androidx.compose.animation.core` is plain Kotlin — so this runs on the JVM
 * with no device and no Compose runtime.
 */
class MotionSpecTest {

    private fun FiniteAnimationSpec<Float>.settleMs(from: Float, to: Float): Long =
        vectorize(Float.VectorConverter).getDurationNanos(
            initialValue = AnimationVector1D(from),
            targetValue = AnimationVector1D(to),
            initialVelocity = AnimationVector1D(0f),
        ) / 1_000_000

    @Test
    fun `pressing a row answers inside the feedback budget`() {
        val ms = Motion.Spring.press.settleMs(1f, Motion.Scale.PRESS)
        assertTrue("press settles in $ms ms", ms <= Motion.FEEDBACK_MAX_MS)
    }

    @Test
    fun `letting go springs back inside the feedback budget`() {
        val ms = Motion.Spring.release.settleMs(Motion.Scale.PRESS, 1f)
        assertTrue("release settles in $ms ms", ms <= Motion.FEEDBACK_MAX_MS)
    }

    @Test
    fun `the heart's pop is a transition, not feedback, and still fits the ceiling`() {
        val out = Motion.Spring.pop.settleMs(1f, Motion.Scale.HEART_POP)
        val back = Motion.Spring.pop.settleMs(Motion.Scale.HEART_POP, 1f)
        assertTrue("pop out settles in $out ms", out <= Motion.MAX_DURATION_MS)
        assertTrue("pop back settles in $back ms", back <= Motion.MAX_DURATION_MS)
    }

    @Test
    fun `a value settling to a new resting place fits the ceiling`() {
        val ms = Motion.Spring.settle.settleMs(1f, Motion.Scale.PAUSED_COVER)
        assertTrue("settle takes $ms ms", ms <= Motion.MAX_DURATION_MS)
    }

    @Test
    fun `the drag sheet lands inside the ceiling over a whole screen of travel`() {
        // The sheet animates an offset in pixels: a tall phone in portrait is ~2400 px, so
        // this is the longest journey it can be asked to make.
        val ms = Motion.Spring.sheet.settleMs(2400f, 0f)
        assertTrue("the sheet settles in $ms ms", ms <= Motion.MAX_DURATION_MS)
    }

    @Test
    fun `the press spring does not overshoot and the release spring does`() {
        assertEquals(1f, Motion.Spring.press.dampingRatio, 0.001f)
        assertTrue(Motion.Spring.release.dampingRatio < 1f)
        assertTrue(Motion.Spring.pop.dampingRatio < Motion.Spring.release.dampingRatio)
        // Pressing in is firmer than springing back, so a finger meets no bounce.
        assertTrue(Motion.Spring.press.stiffness > Motion.Spring.release.stiffness)
    }

    @Test
    fun `every tween fits its budget`() {
        assertTrue(Motion.Tween.feedback.durationMillis <= Motion.FEEDBACK_MAX_MS)
        assertTrue(Motion.Tween.morph.durationMillis <= Motion.MAX_DURATION_MS)
        assertTrue(Motion.Tween.crossfade.durationMillis <= Motion.FEEDBACK_MAX_MS)
        assertTrue(Motion.Tween.burst.durationMillis <= Motion.MAX_DURATION_MS)
        assertTrue(Motion.Tween.stagger.durationMillis <= Motion.MAX_DURATION_MS)
    }

    @Test
    fun `reduce motion is one frame, not a short animation`() {
        assertTrue(Motion.Tween.instant.durationMillis <= 17)
        assertEquals(Motion.Tween.INSTANT_MS, Motion.Tween.instantOf<Float>().durationMillis)
        assertEquals(Motion.Tween.FEEDBACK_MS, Motion.Tween.feedbackOf<Float>().durationMillis)
    }

    @Test
    fun `an ambient loop is never as quick as a reaction`() {
        Motion.Loop.periodsMs.forEach { period ->
            assertTrue("$period ms is too quick for a loop", period >= 2 * Motion.FEEDBACK_MAX_MS)
        }
        // Ordered slowest-last, which is the order of how much each one is meant to be
        // noticed: the bars on the playing row, a shimmer, a breathing illustration.
        assertEquals(Motion.Loop.periodsMs.sorted(), Motion.Loop.periodsMs)
    }

    @Test
    fun `the whole stagger finishes before a screen transition would have`() {
        assertTrue("the stagger takes ${Motion.Stagger.TOTAL_MS} ms", Motion.Stagger.TOTAL_MS <= Motion.MAX_DURATION_MS)
        assertEquals(286, Motion.Stagger.TOTAL_MS)
        // Only the first screenful, so a long list cannot turn into a long animation.
        assertTrue(Motion.Stagger.ROWS in 4..12)
    }

    @Test
    fun `the press scales are a nudge, and a bigger surface moves less`() {
        assertTrue(Motion.Scale.PRESS in 0.9f..0.99f)
        assertTrue(Motion.Scale.CARD_PRESS > Motion.Scale.PRESS)
        assertTrue(Motion.Scale.CARD_PRESS < 1f)
        assertTrue(Motion.Scale.HEART_POP > 1f)
        assertTrue(Motion.Scale.HEART_RING > Motion.Scale.HEART_POP)
        assertTrue(Motion.Scale.PAUSED_COVER < 1f)
        assertTrue(Motion.Scale.SEEK_THUMB > 1f)
    }

    @Test
    fun `the morph turns a quarter and no further`() {
        assertEquals(90f, Motion.MORPH_ROTATION_DEG, 0.001f)
        assertTrue(Motion.MORPH_MS <= Motion.MAX_DURATION_MS)
    }
}
