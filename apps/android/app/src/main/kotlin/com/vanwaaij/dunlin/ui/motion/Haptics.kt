package com.vanwaaij.dunlin.ui.motion

import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.remember
import androidx.compose.ui.hapticfeedback.HapticFeedback
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback

/**
 * The four things this app buzzes for, in one place, so a toggle feels the same everywhere
 * and so there is one file to change if the owner says it buzzes too much.
 *
 * Only two platform effects are used — `LongPress` (a firm thud) and `TextHandleMove` (the
 * platform's clock tick) — because those two exist in every Compose version this project
 * might be built against; the newer `ToggleOn`/`ToggleOff`/`SegmentTick` types would read
 * better still and are the first thing to swap in if the dependency floor moves.
 *
 * Haptics are deliberately **not** gated on "Reduce motion": that switch is about things
 * moving on screen, and someone who turns motion off may well be the person who relies on
 * the buzz. The system's own "Touch feedback" setting already silences all of this.
 */
@Stable
class DunlinHaptics(private val haptics: HapticFeedback) {

    /** A toggle changed state: shuffle, repeat, a switch, a like. */
    fun toggle() = haptics.performHapticFeedback(HapticFeedbackType.LongPress)

    /** Something small passed under the finger: a tick while dragging. */
    fun tick() = haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)

    /** A long press was recognised. */
    fun longPress() = haptics.performHapticFeedback(HapticFeedbackType.LongPress)

    /** A drag crossed the threshold where letting go would commit: a swipe, a sheet. */
    fun threshold() = haptics.performHapticFeedback(HapticFeedbackType.LongPress)
}

@Composable
fun rememberHaptics(): DunlinHaptics {
    val haptics = LocalHapticFeedback.current
    return remember(haptics) { DunlinHaptics(haptics) }
}
