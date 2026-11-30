//! The meter against the levels ITU-R BS.1770 and EBU Tech 3341 publish for synthetic
//! signals, and the round trip the brief asks for: measure a known-level signal, apply
//! the leveling gain, measure again and land on the target.

use super::{LevelingSettings, LoudnessMeter, measured_scale};

const RATE: u32 = 48_000;

/// A sine of `peak` amplitude at `frequency`, interleaved over `channels` identical
/// channels. Five seconds is comfortably more than the 400 ms the gating needs and keeps
/// every test under a millisecond of audio maths.
fn sine(peak: f32, frequency: f32, channels: u16, seconds: f32) -> Vec<f32> {
    let frames = (RATE as f32 * seconds) as usize;
    let mut samples = Vec::with_capacity(frames * channels as usize);
    for frame in 0..frames {
        let phase = std::f32::consts::TAU * frequency * frame as f32 / RATE as f32;
        let value = peak * phase.sin();
        for _ in 0..channels {
            samples.push(value);
        }
    }
    samples
}

fn measure(samples: &[f32], channels: u16) -> super::LoudnessMeasurement {
    let mut meter = LoudnessMeter::new(RATE, channels);
    meter.push(samples);
    meter.measurement().expect("a 5-second sine is measurable")
}

/// BS.1770-4's own calibration case: a full-scale 997 Hz sine in a single channel reads
/// -3.01 LKFS. If this is off, the filter, the gating or the offset is wrong.
#[test]
fn a_full_scale_sine_in_one_channel_reads_minus_three_lufs() {
    let measured = measure(&sine(1.0, 997.0, 1, 5.0), 1);
    assert!(
        (measured.integrated_lufs + 3.01).abs() < 0.1,
        "got {} LUFS",
        measured.integrated_lufs
    );
    assert!((measured.peak - 1.0).abs() < 1e-3, "{}", measured.peak);
}

/// EBU Tech 3341's first compliance case, in the form that follows from the one above:
/// the same sine in both channels of a stereo pair is 3.01 LU louder, so a stereo sine
/// of peak amplitude `a` reads `20·log10(a)` LUFS exactly.
#[test]
fn a_stereo_sine_reads_its_own_peak_level() {
    for dbfs in [-23.0f32, -14.0, -8.0, 0.0] {
        let peak = 10f32.powf(dbfs / 20.0);
        let measured = measure(&sine(peak, 997.0, 2, 5.0), 2);
        assert!(
            (measured.integrated_lufs - dbfs).abs() < 0.1,
            "a stereo {dbfs} dBFS sine measured {} LUFS",
            measured.integrated_lufs
        );
    }
}

/// The measurement must not depend on the rate the track happens to be decoded at.
#[test]
fn the_same_signal_measures_the_same_at_every_sample_rate() {
    for rate in [44_100, 48_000, 96_000, 192_000] {
        let frames = rate as usize * 2;
        let mut meter = LoudnessMeter::new(rate, 2);
        let mut samples = Vec::with_capacity(frames * 2);
        for frame in 0..frames {
            let phase = std::f64::consts::TAU * 997.0 * frame as f64 / rate as f64;
            let value = (0.5 * phase.sin()) as f32;
            samples.push(value);
            samples.push(value);
        }
        meter.push(&samples);
        let lufs = meter
            .measurement()
            .expect("two seconds is measurable")
            .integrated_lufs;
        // 0.5 peak => -6.02 dBFS => -6.02 LUFS.
        assert!((lufs + 6.02).abs() < 0.15, "{rate} Hz measured {lufs} LUFS");
    }
}

#[test]
fn silence_and_a_too_short_fragment_measure_nothing() {
    let mut silent = LoudnessMeter::new(RATE, 2);
    silent.push(&vec![0.0; RATE as usize * 2]);
    assert_eq!(silent.measurement(), None, "silence has no loudness");

    let mut brief = LoudnessMeter::new(RATE, 2);
    // 200 ms: half a gating block, so no block ever closes.
    brief.push(&sine(0.5, 997.0, 2, 0.2));
    assert_eq!(brief.measurement(), None);

    let mut nothing = LoudnessMeter::new(RATE, 2);
    assert_eq!(nothing.measurement(), None);
}

/// The relative gate is the reason an album with a long quiet outro does not read as
/// much quieter than it sounds: 5 seconds of music followed by 20 seconds of near
/// silence has to measure close to the music, not to the average of the two.
#[test]
fn quiet_passages_are_gated_out_of_the_integrated_loudness() {
    let mut meter = LoudnessMeter::new(RATE, 2);
    meter.push(&sine(0.25, 997.0, 2, 5.0));
    meter.push(&sine(0.000_1, 997.0, 2, 20.0));
    let measured = meter.measurement().expect("there was music in there");
    assert!(
        (measured.integrated_lufs + 12.04).abs() < 0.3,
        "the quiet tail dragged the measurement to {} LUFS",
        measured.integrated_lufs
    );
    // The peak still covers everything that went through, loud part included.
    assert!((measured.peak - 0.25).abs() < 1e-3, "{}", measured.peak);
}

/// What the brief asks for: measure a known-level signal, apply the gain the leveling
/// settings derive from it, and the signal measures at the target within 0.5 dB.
#[test]
fn a_measured_signal_reaches_the_target_within_half_a_decibel() {
    let leveling = LevelingSettings {
        enabled: true,
        ..LevelingSettings::default()
    };
    assert_eq!(leveling.target_lufs, -14.0);

    for dbfs in [-8.0f32, -6.0, -3.0, -20.0, -24.0] {
        let samples = sine(10f32.powf(dbfs / 20.0), 997.0, 2, 5.0);
        let measured = measure(&samples, 2);
        let scale = measured_scale(&measured, &leveling);

        let levelled: Vec<f32> = samples.iter().map(|sample| sample * scale).collect();
        let after = measure(&levelled, 2).integrated_lufs;
        assert!(
            (after - leveling.target_lufs).abs() < 0.5,
            "a {dbfs} dBFS signal measured {} LUFS and levelled to {after} LUFS",
            measured.integrated_lufs
        );
        assert!(
            levelled.iter().all(|sample| sample.abs() <= 1.0),
            "leveling a {dbfs} dBFS signal pushed it past full scale"
        );
    }
}

/// A different target is a different gain, with no change anywhere else.
#[test]
fn the_target_is_configurable() {
    let samples = sine(10f32.powf(-6.0 / 20.0), 997.0, 2, 5.0);
    let measured = measure(&samples, 2);
    for target in [-23.0f32, -18.0, -14.0, -11.0] {
        let scale = measured_scale(
            &measured,
            &LevelingSettings {
                enabled: true,
                target_lufs: target,
            },
        );
        let levelled: Vec<f32> = samples.iter().map(|sample| sample * scale).collect();
        let after = measure(&levelled, 2).integrated_lufs;
        assert!(
            (after - target).abs() < 0.5,
            "aiming at {target} LUFS landed on {after} LUFS"
        );
    }
}

/// A track too quiet to reach the target without clipping is brought as far up as its
/// peak allows and no further — short of the target, but never distorted.
#[test]
fn a_track_with_no_headroom_is_left_short_of_the_target_rather_than_clipped() {
    // A square-ish signal: full-scale peaks but only -3 LUFS of loudness, so +11 dB
    // would be needed to reach the target and 0 dB is all that fits.
    let samples: Vec<f32> = (0..RATE as usize * 5)
        .flat_map(|frame| {
            let value = if (frame / 24) % 2 == 0 { 1.0 } else { -1.0 };
            [value, value]
        })
        .collect();
    let measured = measure(&samples, 2);
    let scale = measured_scale(
        &measured,
        &LevelingSettings {
            enabled: true,
            target_lufs: 6.0,
        },
    );
    assert!((measured.peak - 1.0).abs() < 1e-6);
    assert!(
        (scale - 1.0).abs() < 1e-6,
        "a full-scale track cannot grow: {scale}"
    );
}
