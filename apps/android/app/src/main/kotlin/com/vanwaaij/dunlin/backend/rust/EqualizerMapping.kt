package com.vanwaaij.dunlin.backend.rust

import com.vanwaaij.dunlin.domain.BandKind
import com.vanwaaij.dunlin.domain.EqEditTarget
import com.vanwaaij.dunlin.domain.EqPoint
import com.vanwaaij.dunlin.domain.EqPreset
import com.vanwaaij.dunlin.domain.EqualizerSettings
import com.vanwaaij.dunlin.domain.OutputInfo
import com.vanwaaij.dunlin.domain.OutputKind
import com.vanwaaij.dunlin.domain.OutputProfile
import uniffi.dunlin_ffi.BandKind as FfiBandKind
import uniffi.dunlin_ffi.EqEditTarget as FfiEqEditTarget
import uniffi.dunlin_ffi.EqPoint as FfiEqPoint
import uniffi.dunlin_ffi.EqPreset as FfiEqPreset
import uniffi.dunlin_ffi.EqualizerSettings as FfiEqualizerSettings
import uniffi.dunlin_ffi.OutputInfo as FfiOutputInfo
import uniffi.dunlin_ffi.OutputKind as FfiOutputKind
import uniffi.dunlin_ffi.OutputProfile as FfiOutputProfile

/**
 * The equalizer's records and enums, both ways — the same reasoning as [EnumMapping]:
 * pure functions, exhaustive `when`s with no `else`, unit-tested on the JVM with no
 * native library.
 */
internal object EqualizerMapping {

    fun bandKind(kind: FfiBandKind): BandKind = when (kind) {
        FfiBandKind.PEAK -> BandKind.Peak
        FfiBandKind.LOW_SHELF -> BandKind.LowShelf
        FfiBandKind.HIGH_SHELF -> BandKind.HighShelf
        FfiBandKind.LOW_PASS -> BandKind.LowPass
        FfiBandKind.HIGH_PASS -> BandKind.HighPass
    }

    fun bandKind(kind: BandKind): FfiBandKind = when (kind) {
        BandKind.Peak -> FfiBandKind.PEAK
        BandKind.LowShelf -> FfiBandKind.LOW_SHELF
        BandKind.HighShelf -> FfiBandKind.HIGH_SHELF
        BandKind.LowPass -> FfiBandKind.LOW_PASS
        BandKind.HighPass -> FfiBandKind.HIGH_PASS
    }

    fun eqPoint(point: FfiEqPoint): EqPoint =
        EqPoint(bandKind(point.kind), point.frequencyHz, point.gainDb, point.q, point.enabled)

    fun eqPoint(point: EqPoint): FfiEqPoint =
        FfiEqPoint(bandKind(point.kind), point.frequencyHz, point.gainDb, point.q, point.enabled)

    fun eqPreset(preset: FfiEqPreset): EqPreset = when (preset) {
        FfiEqPreset.FLAT -> EqPreset.Flat
        FfiEqPreset.BASS -> EqPreset.Bass
        FfiEqPreset.VOCAL -> EqPreset.Vocal
        FfiEqPreset.ACOUSTIC -> EqPreset.Acoustic
        FfiEqPreset.ROCK -> EqPreset.Rock
        FfiEqPreset.CLASSICAL -> EqPreset.Classical
        FfiEqPreset.CUSTOM -> EqPreset.Custom
    }

    fun eqPreset(preset: EqPreset): FfiEqPreset = when (preset) {
        EqPreset.Flat -> FfiEqPreset.FLAT
        EqPreset.Bass -> FfiEqPreset.BASS
        EqPreset.Vocal -> FfiEqPreset.VOCAL
        EqPreset.Acoustic -> FfiEqPreset.ACOUSTIC
        EqPreset.Rock -> FfiEqPreset.ROCK
        EqPreset.Classical -> FfiEqPreset.CLASSICAL
        EqPreset.Custom -> FfiEqPreset.CUSTOM
    }

    fun equalizerSettings(settings: FfiEqualizerSettings): EqualizerSettings = EqualizerSettings(
        preset = eqPreset(settings.preset),
        customPoints = settings.customPoints.map { eqPoint(it) },
        preampDb = settings.preampDb,
        autoHeadroom = settings.autoHeadroom,
    )

    fun equalizerSettings(settings: EqualizerSettings): FfiEqualizerSettings = FfiEqualizerSettings(
        preset = eqPreset(settings.preset),
        customPoints = settings.customPoints.map { eqPoint(it) },
        preampDb = settings.preampDb,
        autoHeadroom = settings.autoHeadroom,
    )

    fun outputKind(kind: FfiOutputKind): OutputKind = when (kind) {
        FfiOutputKind.SPEAKER -> OutputKind.Speaker
        FfiOutputKind.WIRED -> OutputKind.Wired
        FfiOutputKind.BLUETOOTH -> OutputKind.Bluetooth
        FfiOutputKind.USB -> OutputKind.Usb
        FfiOutputKind.CAR -> OutputKind.Car
        FfiOutputKind.OTHER -> OutputKind.Other
    }

    fun outputKind(kind: OutputKind): FfiOutputKind = when (kind) {
        OutputKind.Speaker -> FfiOutputKind.SPEAKER
        OutputKind.Wired -> FfiOutputKind.WIRED
        OutputKind.Bluetooth -> FfiOutputKind.BLUETOOTH
        OutputKind.Usb -> FfiOutputKind.USB
        OutputKind.Car -> FfiOutputKind.CAR
        OutputKind.Other -> FfiOutputKind.OTHER
    }

    fun outputInfo(info: FfiOutputInfo): OutputInfo =
        OutputInfo(info.key, info.label, outputKind(info.kind))

    fun outputInfo(info: OutputInfo): FfiOutputInfo =
        FfiOutputInfo(info.key, info.label, outputKind(info.kind))

    fun outputProfile(profile: FfiOutputProfile): OutputProfile = OutputProfile(
        key = profile.key,
        label = profile.label,
        kind = outputKind(profile.kind),
        settings = equalizerSettings(profile.settings),
    )

    fun eqEditTarget(target: EqEditTarget): FfiEqEditTarget = when (target) {
        EqEditTarget.Default -> FfiEqEditTarget.Default
        is EqEditTarget.Output -> FfiEqEditTarget.Output(target.key)
    }
}
