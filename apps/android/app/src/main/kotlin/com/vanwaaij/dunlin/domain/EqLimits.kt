package com.vanwaaij.dunlin.domain

/**
 * The shared model's own ranges, by the names the Rust side uses.
 *
 * **The core is still what enforces them.** Every write goes through
 * `Backend.setTargetEqualizer`, and `dunlin_core`'s `EqualizerSettings` conversion runs
 * `ParametricEq::clamped` on the way in, so a value this file got wrong would be corrected
 * rather than obeyed. These numbers exist because a *slider* has to know where its ends
 * are before the value reaches the core, not because the rule lives here — and
 * `EqLimitsParityTest` reads `crates/app-core/src/eq_point.rs`,
 * `parametric_eq.rs`, `equalizer_settings.rs` and `eq_response.rs` out of the checkout and
 * fails if any of them has moved.
 */
object EqLimits {
    /** `app_core::EqPoint::MIN_FREQUENCY_HZ` / `MAX_FREQUENCY_HZ`. */
    const val MIN_FREQUENCY_HZ = 20.0f
    const val MAX_FREQUENCY_HZ = 20_000.0f

    /** `app_core::EqPoint::MIN_GAIN_DB` / `MAX_GAIN_DB`, and the graph's dB axis. */
    const val MIN_GAIN_DB = -15.0f
    const val MAX_GAIN_DB = 15.0f

    /** `app_core::EqPoint::MIN_Q` / `MAX_Q` — a 100x range, hence a log slider. */
    const val MIN_Q = 0.1f
    const val MAX_Q = 10.0f

    /** `app_core::ParametricEq::MIN_POINTS` / `MAX_POINTS`. */
    const val MIN_POINTS = 1
    const val MAX_POINTS = 12

    /** `app_core::PREAMP_MIN_DB` / `PREAMP_MAX_DB`; the ceiling is deliberately low. */
    const val PREAMP_MIN_DB = -15.0f
    const val PREAMP_MAX_DB = 6.0f

    /** `app_core::GRAPH_SAMPLE_RATE`: what the drawn curve is designed at. */
    const val GRAPH_SAMPLE_RATE = 48_000

    /**
     * `app_core::EQ_BAND_Q`, the ten-band equalizer's shared Q and the Q a new point and a
     * NaN-repaired one both land on — about one octave wide.
     */
    const val DEFAULT_Q = 1.41f

    /** `app_core::MAX_OUTPUT_PROFILES`: how many outputs can keep their own EQ. */
    const val MAX_OUTPUT_PROFILES = 32
}
