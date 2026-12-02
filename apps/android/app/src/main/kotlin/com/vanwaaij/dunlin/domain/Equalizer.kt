package com.vanwaaij.dunlin.domain

/**
 * The parametric equalizer and its per-output profiles (phase 16: "eq the car but not
 * the headphones the same way"). Mirrors `dunlin_core::dto`'s equalizer shapes 1:1 —
 * see `backend.rust.EqualizerMapping` for the conversion to and from the generated FFI
 * types. A later worker builds the actual settings screen on this surface.
 */
enum class BandKind {
    Peak,
    LowShelf,
    HighShelf,
    LowPass,
    HighPass,
}

data class EqPoint(
    val kind: BandKind,
    val frequencyHz: Float,
    val gainDb: Float,
    val q: Float,
    val enabled: Boolean,
)

enum class EqPreset {
    Flat,
    Bass,
    Vocal,
    Acoustic,
    Rock,
    Classical,
    Custom,
}

data class EqualizerSettings(
    val preset: EqPreset,
    val customPoints: List<EqPoint>,
    val preampDb: Float,
    val autoHeadroom: Boolean,
)

enum class OutputKind {
    Speaker,
    Wired,
    Bluetooth,
    Usb,
    Car,
    Other,
}

/** The output in use right now, as the host (an `AudioManager` route callback) reports it. */
data class OutputInfo(
    val key: String,
    val label: String,
    val kind: OutputKind,
)

/** One output that has split its own equalizer off from the default. */
data class OutputProfile(
    val key: String,
    val label: String,
    val kind: OutputKind,
    val settings: EqualizerSettings,
)

/** Which profile an editor reads and writes: the default, or one output's own. */
sealed interface EqEditTarget {
    data object Default : EqEditTarget

    data class Output(val key: String) : EqEditTarget
}
