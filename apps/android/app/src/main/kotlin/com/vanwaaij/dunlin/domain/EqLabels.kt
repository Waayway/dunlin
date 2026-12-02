package com.vanwaaij.dunlin.domain

/**
 * The words the desktop uses for the equalizer's enums, so the two apps name the same
 * thing the same way: `eq_design::BandKind::label`, `app_core::EqPreset::label` and
 * `app_core::OutputKind::label`. `EqLabelParityTest` parses those three `match` blocks out
 * of the checkout, so a rename on the desktop fails the Android build.
 */
val BandKind.label: String
    get() = when (this) {
        BandKind.Peak -> "Peak"
        BandKind.LowShelf -> "Low shelf"
        BandKind.HighShelf -> "High shelf"
        BandKind.LowPass -> "Low-pass"
        BandKind.HighPass -> "High-pass"
    }

/**
 * Whether this kind's `gainDb` means anything — `eq_design::BandKind::uses_gain`. A cutoff
 * slope has no "how far up or down", only how sharp its knee is, and the engine ignores
 * gain for both of them.
 */
val BandKind.usesGain: Boolean
    get() = when (this) {
        BandKind.Peak, BandKind.LowShelf, BandKind.HighShelf -> true
        BandKind.LowPass, BandKind.HighPass -> false
    }

val EqPreset.label: String
    get() = when (this) {
        EqPreset.Flat -> "Flat"
        EqPreset.Bass -> "Bass"
        EqPreset.Vocal -> "Vocal"
        EqPreset.Acoustic -> "Acoustic"
        EqPreset.Rock -> "Rock"
        EqPreset.Classical -> "Classical"
        EqPreset.Custom -> "Custom"
    }

val OutputKind.label: String
    get() = when (this) {
        OutputKind.Speaker -> "Speaker"
        OutputKind.Wired -> "Wired"
        OutputKind.Bluetooth -> "Bluetooth"
        OutputKind.Usb -> "USB"
        OutputKind.Car -> "Car"
        OutputKind.Other -> "Other"
    }
