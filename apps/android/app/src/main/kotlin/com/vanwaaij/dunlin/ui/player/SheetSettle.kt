package com.vanwaaij.dunlin.ui.player

/**
 * What a released drag does: finish the journey, or go back where it came from.
 *
 * Pure, and in its own file, because this is the part of a drag gesture that is easy to get
 * wrong and impossible to check by reading: a flick that travelled almost nothing must
 * still commit, a slow drag past the halfway mark must commit, and a slow drag that stopped
 * short must not. `SheetSettleTest` holds all three.
 */
object SheetSettle {

    /**
     * @param travelled how far the drag got, in pixels, always positive
     * @param limit the full journey, in pixels
     * @param velocity the velocity at the moment the finger left, in pixels per second,
     *   positive in the direction of travel
     * @param fraction how much of [limit] a *slow* drag has to cover to commit
     * @param flickVelocity the velocity at which a drag commits however short it was
     */
    fun commits(
        travelled: Float,
        limit: Float,
        velocity: Float,
        fraction: Float,
        flickVelocity: Float,
    ): Boolean {
        if (limit <= 0f) return false
        // A flick wins outright, in either direction: someone who throws the sheet down
        // after dragging it most of the way up means to put it back.
        if (velocity >= flickVelocity) return true
        if (velocity <= -flickVelocity) return false
        return travelled >= limit * fraction
    }
}
