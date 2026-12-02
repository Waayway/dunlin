package com.vanwaaij.dunlin.backend.fake

import com.vanwaaij.dunlin.domain.BandKind
import com.vanwaaij.dunlin.domain.EqLimits
import com.vanwaaij.dunlin.domain.EqPoint
import com.vanwaaij.dunlin.domain.EqPreset
import com.vanwaaij.dunlin.domain.EqualizerSettings
import com.vanwaaij.dunlin.domain.OutputInfo
import com.vanwaaij.dunlin.domain.OutputKind
import kotlin.math.abs
import kotlin.math.ln
import kotlin.math.log2
import kotlin.math.max
import kotlin.math.pow

/**
 * What the Kotlin fake answers the equalizer screen with.
 *
 * **This is not the DSP.** The real curve comes from `eq-design`'s RBJ biquads through
 * `Core::eq_response_curve`, which is the identical function the engine designs its live
 * filters from. What is here is a *shape* with the right qualitative behaviour — a peak
 * that peaks at its own gain, a shelf that settles on one side, a cutoff that rolls off —
 * so the graph, the handles, the clip hint and the auto-preamp button can all be driven
 * without the native library. Numbers off this backend are never audible and never shipped:
 * `debug` runs on `fake`, `staging` and `release` run on `rust`.
 */
internal object FakeEqualizer {

    /** The two outputs the fake pretends are reachable; see `Settings.fakeOutput`. */
    val CAR = OutputInfo("bluetooth:Car (Bluetooth)", "Car (Bluetooth)", OutputKind.Bluetooth)
    val HEADPHONES = OutputInfo("wired", "Headphones (wired)", OutputKind.Wired)

    /** `app_core::EQ_BAND_CENTRES_HZ`: the ISO one-octave series every named preset uses. */
    private val CENTRES = listOf(
        31.5f, 63f, 125f, 250f, 500f, 1_000f, 2_000f, 4_000f, 8_000f, 16_000f,
    )

    /** `app_core::EqPreset::points`' own gain tables, value for value. */
    private val PRESET_GAINS: Map<EqPreset, List<Int>> = mapOf(
        EqPreset.Flat to List(CENTRES.size) { 0 },
        EqPreset.Bass to listOf(6, 5, 3, 1, 0, 0, 0, 0, 0, 0),
        EqPreset.Vocal to listOf(-3, -2, -1, 1, 3, 4, 3, 1, -1, -2),
        EqPreset.Acoustic to listOf(4, 3, 1, 0, 1, 1, 2, 3, 2, 1),
        EqPreset.Rock to listOf(5, 4, 1, -2, -2, -1, 2, 4, 5, 4),
        EqPreset.Classical to listOf(4, 3, 2, 0, -1, -1, 0, 2, 3, 4),
    )

    /** Mirrors `Core::eq_points`, including `ParametricEq`'s one-point floor. */
    fun points(settings: EqualizerSettings): List<EqPoint> {
        PRESET_GAINS[settings.preset]?.let { gains ->
            return CENTRES.zip(gains).map { (hz, gain) ->
                EqPoint(BandKind.Peak, hz, gain.toFloat(), EqLimits.DEFAULT_Q, enabled = true)
            }
        }
        return settings.customPoints.take(EqLimits.MAX_POINTS).ifEmpty {
            listOf(EqPoint(BandKind.Peak, 1_000f, 0f, EqLimits.DEFAULT_Q, enabled = true))
        }
    }

    /** The combined response at `count` log-spaced frequencies, preamp included. */
    fun responseCurve(settings: EqualizerSettings, count: Int): List<Double> {
        if (count <= 0) return emptyList()
        val points = points(settings).filter { it.enabled }
        val ratio = EqLimits.MAX_FREQUENCY_HZ / EqLimits.MIN_FREQUENCY_HZ
        return List(count) { index ->
            val fraction = if (count == 1) 0.0 else index.toDouble() / (count - 1)
            val hz = EqLimits.MIN_FREQUENCY_HZ * ratio.toDouble().pow(fraction)
            settings.preampDb + points.sumOf { responseOf(it, hz.toFloat()) }
        }
    }

    /** The bands' own loudest point, preamp-free — `app_core::peak_boost_db`'s question. */
    fun peakBoostDb(settings: EqualizerSettings): Double {
        val flat = settings.copy(preampDb = 0f)
        return max(0.0, responseCurve(flat, SWEEP).maxOrNull() ?: 0.0)
    }

    /** `app_core::auto_preamp_db`: just enough pre-amp to undo the boost. */
    fun autoPreampDb(settings: EqualizerSettings): Float {
        val peak = peakBoostDb(settings)
        if (peak <= 0.0) return 0f
        return (-peak).toFloat().coerceIn(EqLimits.PREAMP_MIN_DB, EqLimits.PREAMP_MAX_DB)
    }

    /**
     * One point's contribution in dB at `hz`. A bell in *octaves* for a peak (which is how
     * Q reads), a smooth step for a shelf, and a −12 dB/octave slope past a cutoff.
     */
    private fun responseOf(point: EqPoint, hz: Float): Double {
        if (hz <= 0f || point.frequencyHz <= 0f) return 0.0
        val octaves = log2(hz / point.frequencyHz).toDouble()
        return when (point.kind) {
            BandKind.Peak -> {
                val width = max(0.05, BELL_OCTAVES / point.q.toDouble())
                point.gainDb * kotlin.math.exp(-(octaves / width).pow(2) * ln(2.0))
            }

            BandKind.LowShelf -> point.gainDb * step(-octaves, point.q)
            BandKind.HighShelf -> point.gainDb * step(octaves, point.q)
            // Butterworth-ish: −3 dB at the corner, then 12 dB per octave away from it.
            BandKind.LowPass -> if (octaves <= 0) -CORNER_DB * shoulder(-octaves) else -SLOPE_DB * octaves
            BandKind.HighPass -> if (octaves >= 0) -CORNER_DB * shoulder(octaves) else SLOPE_DB * octaves
        }
    }

    /** 0 below the corner, 1 well above it; `q` read as the shelf slope, as the core does. */
    private fun step(octaves: Double, q: Float): Double {
        val slope = max(0.1, q.toDouble())
        return 1.0 / (1.0 + 2.0.pow(-octaves * slope * 2))
    }

    /** The little dip right at a cutoff's own corner, fading out an octave away. */
    private fun shoulder(octaves: Double): Double = max(0.0, 1.0 - abs(octaves))

    /** How wide a Q of 1 is, in octaves — chosen so 1.41 comes out near one octave. */
    private const val BELL_OCTAVES = 1.41

    private const val CORNER_DB = 3.0
    private const val SLOPE_DB = 12.0

    /** How many frequencies [peakBoostDb] searches; the core sweeps a similar grid. */
    private const val SWEEP = 256
}
