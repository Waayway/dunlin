package com.vanwaaij.dunlin.ui.screens.equalizer

import com.vanwaaij.dunlin.domain.EqLimits
import kotlin.math.abs
import kotlin.math.asinh
import kotlin.math.ln
import kotlin.math.log10
import kotlin.math.pow
import kotlin.math.sqrt

/**
 * The graph's axis maths and its hit tests, as `0f..1f` fractions of the canvas — the
 * Kotlin twin of the desktop's `pages/settings/equalizer/axis.rs`, function for function,
 * so a frequency sits at the same place on both screens.
 *
 * Fractions and not pixels on purpose: nothing here knows about Compose, so the whole of
 * "which handle did that finger land on" is an ordinary JVM unit test ([EqAxisTest]) rather
 * than something only a device could check. [EqGraph] is the only file that turns a
 * fraction into a pixel.
 */
object EqAxis {

    /**
     * Where `hz` falls across the width: 0 at 20 Hz, 1 at 20 kHz, logarithmic between —
     * the ear (and the gridlines at 100 Hz / 1 kHz / 10 kHz) hears octaves, not hertz.
     */
    fun hzToFraction(hz: Float): Float {
        val clamped = hz.coerceIn(EqLimits.MIN_FREQUENCY_HZ, EqLimits.MAX_FREQUENCY_HZ)
        return (log10(clamped / EqLimits.MIN_FREQUENCY_HZ) / log10(SPAN)).toFloat()
    }

    /** The inverse of [hzToFraction], clamped to the axis's own range. */
    fun fractionToHz(fraction: Float): Float =
        EqLimits.MIN_FREQUENCY_HZ * SPAN.pow(fraction.coerceIn(0f, 1f))

    /**
     * Where `gainDb` falls down the height: 0 at the top (+15 dB), 1 at the bottom
     * (−15 dB) — Compose's y grows downward, as gpui's does.
     */
    fun dbToFraction(gainDb: Float): Float {
        val clamped = gainDb.coerceIn(EqLimits.MIN_GAIN_DB, EqLimits.MAX_GAIN_DB)
        return 1f - (clamped - EqLimits.MIN_GAIN_DB) / GAIN_RANGE
    }

    /** The inverse of [dbToFraction]. */
    fun fractionToDb(fraction: Float): Float =
        EqLimits.MAX_GAIN_DB - fraction.coerceIn(0f, 1f) * GAIN_RANGE

    /**
     * Q on a slider's own `0f..1f`: logarithmic, like the frequency axis, because
     * 0.1..10 is a 100x range where a linear slider would spend almost all its travel
     * above 1.
     */
    fun qToFraction(q: Float): Float {
        val clamped = q.coerceIn(EqLimits.MIN_Q, EqLimits.MAX_Q)
        return (log10(clamped / EqLimits.MIN_Q) / log10(Q_SPAN)).toFloat()
    }

    /** The inverse of [qToFraction]. */
    fun fractionToQ(fraction: Float): Float =
        EqLimits.MIN_Q * Q_SPAN.pow(fraction.coerceIn(0f, 1f))

    /**
     * Gain on a horizontal slider's own `0f..1f`: linear, left to right — the opposite
     * sense from [dbToFraction]'s top-to-bottom graph axis, since a slider's left end is
     * its minimum.
     */
    fun gainToSliderFraction(gainDb: Float): Float =
        (gainDb.coerceIn(EqLimits.MIN_GAIN_DB, EqLimits.MAX_GAIN_DB) - EqLimits.MIN_GAIN_DB) / GAIN_RANGE

    /**
     * The inverse of [gainToSliderFraction], with the desktop's own detent: a fraction
     * landing within [GAIN_DETENT_FRACTION] of 0 dB snaps to exactly 0 dB, so flat is easy
     * to find and stay on with a thumb.
     */
    fun fractionToGainSlider(fraction: Float): Float {
        val clamped = fraction.coerceIn(0f, 1f)
        if (abs(clamped - gainToSliderFraction(0f)) < GAIN_DETENT_FRACTION) return 0f
        return EqLimits.MIN_GAIN_DB + clamped * GAIN_RANGE
    }

    /** The preamp slider's own `0f..1f`; linear across −15..+6 dB. */
    fun preampToFraction(preampDb: Float): Float =
        (preampDb.coerceIn(EqLimits.PREAMP_MIN_DB, EqLimits.PREAMP_MAX_DB) - EqLimits.PREAMP_MIN_DB) /
            PREAMP_RANGE

    /** The inverse of [preampToFraction], with the same 0 dB detent the gain slider has. */
    fun fractionToPreamp(fraction: Float): Float {
        val clamped = fraction.coerceIn(0f, 1f)
        if (abs(clamped - preampToFraction(0f)) < GAIN_DETENT_FRACTION) return 0f
        return EqLimits.PREAMP_MIN_DB + clamped * PREAMP_RANGE
    }

    /**
     * A peaking band's −3 dB bandwidth in octaves: the standard
     * `BW = 2·asinh(1/(2Q)) / ln 2`. At Q = 1.41 this is almost exactly one octave, the
     * spacing the ten fixed ISO centres relied on. Only used to shade the selected point's
     * region; the engine designs its filter from Q directly.
     */
    fun qBandwidthOctaves(q: Float): Float {
        if (q <= 0f) return 0f
        return (2.0 * asinh(1.0 / (2.0 * q)) / ln(2.0)).toFloat()
    }

    /**
     * The index of the handle in `positions` (each an (x, y) fraction) nearest `at`, if it
     * is within `maxDistance`. The hit test behind tap-to-select, drag and double-tap.
     * Null for an empty list or when nothing is close enough — which is what makes
     * long-press-to-add unambiguous.
     */
    fun nearest(positions: List<Pair<Float, Float>>, at: Pair<Float, Float>, maxDistance: Float): Int? =
        positions.indices
            .map { it to distance(positions[it], at) }
            .filter { it.second <= maxDistance }
            .minByOrNull { it.second }
            ?.first

    /**
     * The index of the handle whose x is nearest `atX` — "which point does this part of the
     * curve belong to". Never null for a non-empty list: unlike [nearest], an x on the
     * curve is never too far from every point, because the curve exists everywhere. This is
     * what makes grabbing the *curve* grab the nearest point by frequency, as on the
     * desktop.
     */
    fun nearestByX(xFractions: List<Float>, atX: Float): Int? =
        xFractions.indices.minByOrNull { abs(xFractions[it] - atX) }

    /** Whether `atY` counts as "on" a curve whose own y there is `curveY`. */
    fun nearCurve(atY: Float, curveY: Float, maxDistance: Float): Boolean =
        abs(atY - curveY) <= maxDistance

    /**
     * The drawn curve's y fraction at x fraction `x`, read off `curveDb` — the very list
     * the core answered `eqResponseCurve` with, linearly interpolated between its
     * log-spaced samples. Reading the *drawn* curve rather than recomputing it is what
     * makes curve-grab test against what is visibly on screen, and is why no dB maths is
     * duplicated on this side of the FFI.
     */
    fun curveYFraction(curveDb: List<Double>, x: Float): Float? {
        if (curveDb.isEmpty()) return null
        if (curveDb.size == 1) return dbToFraction(curveDb[0].toFloat())
        val position = x.coerceIn(0f, 1f) * (curveDb.size - 1)
        val low = position.toInt().coerceIn(0, curveDb.size - 1)
        val high = (low + 1).coerceAtMost(curveDb.size - 1)
        val blend = position - low
        val db = curveDb[low] * (1 - blend) + curveDb[high] * blend
        return dbToFraction(db.toFloat())
    }

    private fun distance(a: Pair<Float, Float>, b: Pair<Float, Float>): Float =
        sqrt((a.first - b.first).let { it * it } + (a.second - b.second).let { it * it })

    private val SPAN = EqLimits.MAX_FREQUENCY_HZ / EqLimits.MIN_FREQUENCY_HZ
    private val Q_SPAN = EqLimits.MAX_Q / EqLimits.MIN_Q
    private val GAIN_RANGE = EqLimits.MAX_GAIN_DB - EqLimits.MIN_GAIN_DB
    private val PREAMP_RANGE = EqLimits.PREAMP_MAX_DB - EqLimits.PREAMP_MIN_DB

    /**
     * How close to 0 dB a dragged slider has to land to snap there. The desktop's own
     * number (`axis.rs`'s `GAIN_DETENT_FRACTION`), kept rather than widened for a thumb:
     * Material's slider already has `steps`, and a wider detent on a 200 dp track would
     * swallow ±0.5 dB.
     */
    const val GAIN_DETENT_FRACTION = 0.015f

    /**
     * How far from a handle a touch still counts as that handle, as a fraction of the
     * graph. A 48 dp target on a ~340 dp wide, 220 dp tall graph is about 0.14 of the
     * width — see [EqGraph], which converts it per axis so the target is round in dp and
     * not in fractions.
     */
    const val TOUCH_SLOP_FRACTION = 0.07f

    /** How far from the drawn curve a touch counts as grabbing the curve. */
    const val CURVE_SLOP_FRACTION = 0.08f

    /** The decade gridlines the desktop draws, and labels. */
    val GRIDLINES_HZ = listOf(100f, 1_000f, 10_000f)

    /** The dB gridlines: the ends, the halves and flat. */
    val GRIDLINES_DB = listOf(15f, 7.5f, 0f, -7.5f, -15f)
}
