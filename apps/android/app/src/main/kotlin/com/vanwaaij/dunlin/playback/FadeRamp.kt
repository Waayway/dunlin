package com.vanwaaij.dunlin.playback

/**
 * The volume steps of the optional fade-in that a resume request can apply (0, 2 or 5
 * seconds). Pure, so the shape of the ramp is a unit test and not something only a car can
 * show.
 *
 * The ramp is linear in the backend's volume *position* (0..1), which is already a
 * logarithmic curve on the desktop side (phase 6i), so a linear ramp over the position is
 * a smooth ramp in decibels. The last step is always exactly the target volume: a fade
 * that ends at 0.97 would quietly lower the owner's volume on every drive.
 */
object FadeRamp {

    const val STEP_MS = 100L

    fun steps(seconds: Int, target: Float, stepMs: Long = STEP_MS): List<Float> {
        if (seconds <= 0 || target <= 0f) return emptyList()
        val count = ((seconds * 1000L) / stepMs).toInt().coerceAtLeast(1)
        return (1..count).map { step ->
            if (step == count) target else target * step / count
        }
    }
}
