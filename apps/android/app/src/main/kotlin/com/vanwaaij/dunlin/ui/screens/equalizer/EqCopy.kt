package com.vanwaaij.dunlin.ui.screens.equalizer

import com.vanwaaij.dunlin.domain.BandKind
import com.vanwaaij.dunlin.domain.OutputInfo
import com.vanwaaij.dunlin.domain.label
import kotlin.math.abs
import kotlin.math.roundToInt

/**
 * Every sentence and every number format on this screen, as pure functions.
 *
 * The wording is the desktop page's own (`pages/settings/equalizer/preamp_row.rs`,
 * `auto_headroom_row.rs`, `preset_row.rs`, `output_row.rs`) so the two apps explain the
 * same control the same way — a listener who read the trade-off once should not have to
 * work it out again on the phone. Pure and in one file so [EqCopyTest] can assert the
 * branches that matter (the clip warning flips with the headroom switch) without a device.
 */
object EqCopy {

    /** "20 Hz", "1.0 kHz", "16 kHz" — a frequency as a listener reads it. */
    fun hz(value: Float): String = when {
        value >= 10_000f -> "${(value / 1_000f).roundToInt()} kHz"
        value >= 1_000f -> "%.1f kHz".format(value / 1_000f)
        value >= 100f -> "${value.roundToInt()} Hz"
        else -> "%.1f Hz".format(value)
    }

    /** A gain or a pre-amp, always signed, so +0.0 and −0.0 cannot be confused. */
    fun db(value: Float): String = if (abs(value) < 0.05f) "0.0 dB" else "%+.1f dB".format(value)

    fun q(value: Float): String = "%.2f".format(value)

    /** The label a gain control carries; a cutoff slope has no gain to show. */
    fun gainLabel(kind: BandKind): String =
        if (kind.usesGainHere()) "Gain" else "Gain (ignored by ${kind.label})"

    /**
     * The pre-amp's hint, and whether it is a warning (shown in the danger colour) rather
     * than routine information — `preamp_row.rs`'s own two branches:
     *
     * - nothing boosts: what the pre-amp is for;
     * - something boosts and **automatic headroom is on**: the bands are already kept clear
     *   of full scale, so it is the pre-amp stacked on top that can still clip — the old
     *   warning, unchanged;
     * - something boosts and headroom is **off**: nothing pre-emptively protects the bands
     *   either, but the equalizer stage's limiter catches what gets through. That is
     *   reassurance, not a warning, so it is not red and it does not tell anyone to turn
     *   the pre-amp down.
     */
    fun preampHint(peakBoostDb: Double, preampDb: Float, autoHeadroom: Boolean): Pair<String, Boolean> {
        if (peakBoostDb <= 0.0) {
            return "Applied before the bands. Pull it down to make room for a boost, or up " +
                "if the whole curve plays back too quiet." to false
        }
        val loudest = peakBoostDb.toFloat() + preampDb
        val tail = if (autoHeadroom) {
            "May clip: lower the preamp."
        } else {
            "Peaks above full scale will be limited."
        }
        return "The bands boost by up to %.1f dB; with this pre-amp the loudest point reaches %+.1f dB. %s"
            .format(peakBoostDb, loudest, tail) to autoHeadroom
    }

    const val AUTO_HEADROOM_TITLE = "Automatic headroom"

    /** `auto_headroom_row.rs`'s explanation, word for word. */
    const val AUTO_HEADROOM_BODY =
        "Turns the whole signal down by the bands' own peak boost so nothing can clip on " +
            "its own — but that means pushing a band up can make the music quieter " +
            "overall. Off (the default) keeps a boosted band at its own gain; a peak above " +
            "full scale is still caught, just by limiting it rather than by turning " +
            "everything down ahead of time."

    /** `preset_row.rs`'s two-branch subtitle. */
    fun presetHint(isFlat: Boolean): String = if (isFlat) {
        "Flat: the equalizer is bypassed and tracks play exactly as mastered."
    } else {
        "Applies to everything that plays, straight away. Drag a point on the graph, or " +
            "use the fields below it, to shape the curve."
    }

    /** The Output row's own line: "Output: Car (Bluetooth)". */
    fun outputLine(output: OutputInfo?): String =
        output?.let { "Output: ${it.label} (${it.kind.label})" } ?: "Output: not known yet"

    const val NO_OUTPUT_BODY = "Play something to find out which output is in use."

    fun separateEqButton(output: OutputInfo): String = "Use a separate EQ for ${output.label}"

    fun defaultEqButton(output: OutputInfo): String = "Use the default EQ for ${output.label}"

    /** Shown when Default is on screen but the live output is overriding it. */
    fun overriddenNote(output: OutputInfo): String =
        "${output.label} has its own EQ, so this one is not in use right now."

    const val OUTPUTS_LIST_TITLE = "Outputs with their own EQ"

    const val OUTPUTS_LIST_EMPTY =
        "None yet. Every output plays the default curve above."

    /** The graph's one-line instruction, because a touch graph has no tooltips. */
    const val GRAPH_HELP =
        "Drag a point to move it. Drag the curve to grab the nearest point. Double-tap a " +
            "point to flatten it, long-press an empty spot to add one, and pinch over the " +
            "selected point to widen or narrow it."

    private fun BandKind.usesGainHere(): Boolean =
        this != BandKind.LowPass && this != BandKind.HighPass
}
