//! What the equalizer does to real signals: the three claims the brief asks for (flat is
//! a bypass, a boosted band is worth what it says at its centre, a full-scale sine never
//! comes out over full scale) plus the curves the settings page can actually produce.

use super::{EqBand, EqCurve, Equalizer};

const RATE: u32 = 48_000;
const Q: f32 = 1.41;

/// The ten centres `app_core::EQ_BAND_CENTRES_HZ` drives this crate with. Written out
/// here rather than imported: `audio-engine` deliberately has no `app-core` dependency.
const CENTRES: [f32; 10] = [
    31.5, 63.0, 125.0, 250.0, 500.0, 1_000.0, 2_000.0, 4_000.0, 8_000.0, 16_000.0,
];

fn curve(gains: [f32; 10]) -> EqCurve {
    EqCurve::new(
        CENTRES
            .iter()
            .zip(gains)
            .map(|(frequency, gain)| EqBand::new(*frequency, gain, Q)),
    )
}

/// A mono sine of `frequency` Hz at `amplitude`, `seconds` long.
fn sine(frequency: f32, amplitude: f32, seconds: f32) -> Vec<f32> {
    let frames = (seconds * RATE as f32) as usize;
    (0..frames)
        .map(|index| {
            (std::f32::consts::TAU * frequency * index as f32 / RATE as f32).sin() * amplitude
        })
        .collect()
}

fn rms(samples: &[f32]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum: f64 = samples.iter().map(|s| *s as f64 * *s as f64).sum();
    (sum / samples.len() as f64).sqrt()
}

/// What the whole stage — headroom included — does to a steady sine at `frequency`, in dB.
/// The first 100 ms are dropped so the filters are settled rather than starting up (the
/// 31.5 Hz band's own time constant is about 14 ms).
fn stage_gain_db(curve: &EqCurve, frequency: f32) -> f64 {
    let input = sine(frequency, 0.5, 1.0);
    let mut output = input.clone();
    Equalizer::new(curve, RATE, 1, 0.0, true).process(&mut output);
    let settled = RATE as usize / 10;
    20.0 * (rms(&output[settled..]) / rms(&input[settled..])).log10()
}

#[test]
fn a_flat_equalizer_is_bit_identical_to_bypass() {
    let flat = curve([0.0; 10]);
    assert!(flat.is_flat(), "a curve of zeros has nothing to apply");
    let mut stage = Equalizer::new(&flat, RATE, 2, 0.0, true);

    // Something with every exponent in it, so "bit-identical" is a real claim and not a
    // statement about a handful of round numbers.
    let original: Vec<f32> = (0..4_096)
        .map(|index| {
            let phase = std::f32::consts::TAU * 440.0 * index as f32 / RATE as f32;
            phase.sin() * (0.5 + 0.49 * (index as f32 / 4_096.0))
        })
        .collect();
    let mut samples = original.clone();
    stage.process(&mut samples);
    assert_eq!(
        samples.iter().map(|s| s.to_bits()).collect::<Vec<_>>(),
        original.iter().map(|s| s.to_bits()).collect::<Vec<_>>(),
        "flat has to be a bypass, bit for bit"
    );
}

/// The brief's measurement: a +6 dB band is worth +6 dB at its centre, within 0.5 dB.
///
/// Measured by pushing a sine through the whole stage and taking the stage's own headroom
/// back off the result, because the headroom is the level the *rest* of the track sits at:
/// what a listener gets for turning 1 kHz up by 6 dB is 1 kHz 6 dB above everything else,
/// which is exactly this difference.
#[test]
fn a_six_db_band_measures_six_db_at_its_centre() {
    for (index, centre) in CENTRES.iter().enumerate() {
        let mut gains = [0.0; 10];
        gains[index] = 6.0;
        let curve = curve(gains);
        let headroom = Equalizer::new(&curve, RATE, 1, 0.0, true).headroom_db();
        let at_centre = stage_gain_db(&curve, *centre);
        let band_worth = at_centre - headroom;
        assert!(
            (band_worth - 6.0).abs() < 0.5,
            "{centre} Hz turned up by 6 dB measured {band_worth} dB above the rest"
        );
        assert!(
            at_centre <= 0.0,
            "the headroom has to keep even the boosted band at or below unity, \
             not {at_centre} dB"
        );
    }
}

/// The same claim about the curve's design, independent of any signal: the response at a
/// band's centre is the gain the band was given.
#[test]
fn the_curves_response_at_a_centre_is_that_bands_gain() {
    for gain in [-12.0, -6.0, 6.0, 12.0] {
        let mut gains = [0.0; 10];
        gains[5] = gain;
        let response = curve(gains).magnitude_db(1_000.0, RATE);
        assert!(
            (response - gain as f64).abs() < 0.5,
            "a {gain} dB band at 1 kHz responds {response} dB"
        );
    }
}

/// The brief's clipping test, at every band centre and between them, for the curves the
/// settings page can produce — including the most extreme one it can (every band at the
/// ±12 dB limit).
#[test]
fn no_sample_exceeds_full_scale_for_a_full_scale_sine() {
    let curves = [
        ("every band at +12", curve([12.0; 10])),
        ("every band at -12", curve([-12.0; 10])),
        (
            "alternating ±12",
            curve([
                12.0, -12.0, 12.0, -12.0, 12.0, -12.0, 12.0, -12.0, 12.0, -12.0,
            ]),
        ),
        (
            "bass",
            curve([6.0, 5.0, 3.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
        ),
        (
            "rock",
            curve([5.0, 4.0, 1.0, -2.0, -2.0, -1.0, 2.0, 4.0, 5.0, 4.0]),
        ),
        (
            "vocal",
            curve([-3.0, -2.0, -1.0, 1.0, 3.0, 4.0, 3.0, 1.0, -1.0, -2.0]),
        ),
    ];
    // The centres, the half-octave points between them (where two boosted neighbours
    // overlap, which is the worst case the headroom is computed for), and the extremes.
    let mut frequencies = vec![20.0, 50.0, 15_000.0, 20_000.0];
    for centre in CENTRES {
        frequencies.push(centre);
        frequencies.push(centre * std::f32::consts::SQRT_2);
    }

    for (name, curve) in curves {
        for frequency in &frequencies {
            let mut samples = sine(*frequency, 1.0, 0.2);
            Equalizer::new(&curve, RATE, 1, 0.0, true).process(&mut samples);
            let peak = samples.iter().fold(0.0f32, |peak, s| peak.max(s.abs()));
            assert!(
                peak <= 1.0,
                "{name} at {frequency} Hz reached {peak}, which clips"
            );
            assert!(peak > 0.0, "{name} at {frequency} Hz produced silence");
        }
    }
}

/// Full scale at the same rates the decoder actually hands over, so the headroom is not
/// something that only works out at 48 kHz.
#[test]
fn full_scale_stays_inside_full_scale_at_every_output_rate() {
    for rate in [44_100u32, 48_000, 88_200, 96_000, 192_000] {
        let curve = curve([12.0; 10]);
        let frames = rate as usize / 5;
        for frequency in [60.0f32, 1_000.0, 5_000.0, 12_000.0] {
            let mut samples: Vec<f32> = (0..frames)
                .map(|index| (std::f32::consts::TAU * frequency * index as f32 / rate as f32).sin())
                .collect();
            Equalizer::new(&curve, rate, 1, 0.0, true).process(&mut samples);
            let peak = samples.iter().fold(0.0f32, |peak, s| peak.max(s.abs()));
            assert!(peak <= 1.0, "{frequency} Hz at {rate} Hz reached {peak}");
        }
    }
}

/// Stereo in, stereo out, with the left channel's filtering not leaking into the right:
/// the same signal in both channels has to come out the same in both.
#[test]
fn both_channels_get_the_same_curve() {
    let mut samples = Vec::new();
    for sample in sine(800.0, 0.4, 0.1) {
        samples.push(sample);
        samples.push(sample);
    }
    Equalizer::new(
        &curve([0.0, 0.0, 0.0, 6.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
        RATE,
        2,
        0.0,
        true,
    )
    .process(&mut samples);
    for frame in samples.chunks(2) {
        assert_eq!(frame[0], frame[1], "the two channels drifted apart");
    }
}
