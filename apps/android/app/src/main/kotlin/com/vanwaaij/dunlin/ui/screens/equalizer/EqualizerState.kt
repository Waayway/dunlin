package com.vanwaaij.dunlin.ui.screens.equalizer

import androidx.compose.runtime.Immutable
import com.vanwaaij.dunlin.domain.EqEditTarget
import com.vanwaaij.dunlin.domain.EqLimits
import com.vanwaaij.dunlin.domain.EqPoint
import com.vanwaaij.dunlin.domain.EqPreset
import com.vanwaaij.dunlin.domain.EqualizerSettings
import com.vanwaaij.dunlin.domain.OutputInfo
import com.vanwaaij.dunlin.domain.OutputProfile
import com.vanwaaij.dunlin.domain.usesGain
import kotlin.math.abs

/**
 * Everything the equalizer screen draws, in one immutable snapshot.
 *
 * [points] and [curveDb] are *answers from the core*, not things this class works out:
 * `Backend.eqPoints` resolves a named preset to the ten points its handles sit on, and
 * `Backend.eqResponseCurve` is the identical function the engine designs its live filters
 * from. Keeping them in the state rather than recomputing them in the composable is what
 * makes the screen's whole appearance a value a unit test can assert on
 * ([EqualizerViewModelTest]).
 */
@Immutable
data class EqualizerState(
    /** Which profile every control on the screen reads and writes. */
    val target: EqEditTarget = EqEditTarget.Default,
    val settings: EqualizerSettings = FLAT,
    /** One handle per entry; a named preset's own points, or the drawn curve. */
    val points: List<EqPoint> = emptyList(),
    /** The drawn response, log-spaced across 20 Hz–20 kHz, pre-amp included. */
    val curveDb: List<Double> = emptyList(),
    val selected: Int = 0,
    /** The route the app last reported to the core; null means nothing has. */
    val currentOutput: OutputInfo? = null,
    /** Every output that has split its own EQ off from the default. */
    val profiles: List<OutputProfile> = emptyList(),
    val peakBoostDb: Double = 0.0,
    /** What the "Auto preamp" button would set, from the core. */
    val autoPreampDb: Float = 0f,
    /**
     * True when the current output's name is missing *and* asking for `BLUETOOTH_CONNECT`
     * could supply it — the only situation in which this screen offers the permission.
     */
    val canAskForOutputName: Boolean = false,
) {
    val selectedPoint: EqPoint? get() = points.getOrNull(selected)

    /** Does the output that is playing have its own EQ, rather than using the default? */
    val currentOutputHasProfile: Boolean
        get() = currentOutput != null && profiles.any { it.key == currentOutput.key }

    /** Default is on screen, but the output that is playing is overriding it. */
    val editingDefaultWhileOverridden: Boolean
        get() = target == EqEditTarget.Default && currentOutputHasProfile

    /**
     * Whether the equalizer does nothing — `app_core::EqualizerSettings::is_flat`, point
     * for point: a disabled point is flat, a gain-using point is flat at 0 dB, and a
     * cutoff never is (it filters whatever its gain says). Plus a pre-amp of 0. The one
     * case the engine passes through bit for bit, and what the preset hint reads.
     */
    val isFlat: Boolean
        get() = settings.preampDb == 0f && points.all { point ->
            !point.enabled || (point.kind.usesGain && abs(point.gainDb) < FLAT_EPSILON)
        }

    val canAddPoint: Boolean get() = points.size < EqLimits.MAX_POINTS

    val canRemovePoint: Boolean get() = points.size > EqLimits.MIN_POINTS

    /** The (x, y) fraction of every handle, for [EqAxis.nearest] and for drawing. */
    val handleFractions: List<Pair<Float, Float>>
        get() = points.map { point ->
            EqAxis.hzToFraction(point.frequencyHz) to handleYFraction(point)
        }

    /**
     * Where a handle sits vertically. A peak or a shelf sits at its own gain; a
     * low/high-pass has no gain to sit at, so it rides the drawn curve at its cutoff —
     * the same place the desktop puts it (`app_core::point_handle_db`), read off the curve
     * the core already answered with rather than by designing the filter twice.
     */
    fun handleYFraction(point: EqPoint): Float {
        if (point.kind.usesGain) return EqAxis.dbToFraction(point.gainDb)
        val x = EqAxis.hzToFraction(point.frequencyHz)
        return EqAxis.curveYFraction(curveDb, x) ?: EqAxis.dbToFraction(0f)
    }

    companion object {
        val FLAT = EqualizerSettings(EqPreset.Flat, emptyList(), 0f, autoHeadroom = false)

        /** `app_core::EqPoint::is_flat`'s own tolerance. */
        private const val FLAT_EPSILON = 1e-4f
    }
}
