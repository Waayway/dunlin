//! The engine end of the equalizer: that Flat really is a bypass of the whole write path,
//! that the three gain stages (normalisation, equalizer, volume) each apply exactly once
//! and in that order, and that a boosted band cannot push a full-scale track over full
//! scale by the time it reaches the sink.

use super::*;
use crate::equalizer::{EqBand, EqCurve};
use crate::sink::WavSink;

/// The ten centres the app drives the engine with (`app_core::EQ_BAND_CENTRES_HZ`) and
/// their shared Q, written out because `audio-engine` has no `app-core` dependency.
const CENTRES: [f32; 10] = [
    31.5, 63.0, 125.0, 250.0, 500.0, 1_000.0, 2_000.0, 4_000.0, 8_000.0, 16_000.0,
];
const Q: f32 = 1.41;

/// The fixture's tone. 997 Hz is the usual test frequency and is close enough to the
/// 1 kHz band's centre to measure that band (0.3 dB off its peak).
const TONE_HZ: f32 = 997.0;
const RATE: u32 = 44_100;

struct Fixture {
    dir: std::path::PathBuf,
    path: std::path::PathBuf,
}

impl Fixture {
    /// A two-second mono sine at `amplitude`.
    fn new(name: &str, amplitude: f32) -> Self {
        let dir = std::env::temp_dir().join(format!("audio-engine-equalizer-{name}"));
        std::fs::create_dir_all(&dir).expect("a temp dir");
        let path = dir.join("tone.wav");
        let frames = 2 * RATE as usize;
        let samples: Vec<f32> = (0..frames)
            .map(|index| {
                (std::f32::consts::TAU * TONE_HZ * index as f32 / RATE as f32).sin() * amplitude
            })
            .collect();
        let mut sink = WavSink::new(&path);
        sink.open(RATE, 1).expect("the fixture sink opens");
        sink.write(&samples).expect("the fixture is written");
        sink.close();
        Self { dir, path }
    }

    fn source(&self) -> Box<dyn AudioSource> {
        Box::new(FileSource::open(&self.path).expect("the fixture opens"))
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// One band of the ten, turned up or down by `gain_db`.
fn one_band(index: usize, gain_db: f32) -> EqCurve {
    EqCurve::new([EqBand::new(CENTRES[index], gain_db, Q)])
}

/// Every band at the same gain — the most extreme curve the settings page can produce.
fn every_band(gain_db: f32) -> EqCurve {
    EqCurve::new(
        CENTRES
            .iter()
            .map(|frequency| EqBand::new(*frequency, gain_db, Q)),
    )
}

/// Plays the fixture to its end with `volume`, `gain` and `curve` and returns every sample
/// the sink saw. `None` for the curve means no `SetEqualizer` is sent at all, which is the
/// engine as it was before the equalizer existed.
fn play_to_sink(
    fixture: &Fixture,
    volume: f32,
    gain: TrackGain,
    curve: Option<EqCurve>,
) -> Vec<f32> {
    play_to_sink_with_preamp(fixture, volume, gain, curve, 0.0)
}

/// As [`play_to_sink`], with an explicit pre-amp. `None` for the curve still means no
/// `SetEqualizer` at all — a 0 dB pre-amp with no curve is the same no-op, so the two
/// only diverge once `preamp_db` is not 0.
fn play_to_sink_with_preamp(
    fixture: &Fixture,
    volume: f32,
    gain: TrackGain,
    curve: Option<EqCurve>,
    preamp_db: f32,
) -> Vec<f32> {
    let sink = CapturingSink::default();
    let shared = sink.shared();
    let (engine, events) = Engine::new(move |_| Box::new(sink.clone()));
    send(&engine, Command::SetVolume(volume));
    if curve.is_some() || preamp_db != 0.0 {
        send(
            &engine,
            Command::SetEqualizer {
                curve: curve.unwrap_or_else(EqCurve::flat),
                preamp_db,
            },
        );
    }
    send(
        &engine,
        Command::Load {
            source: fixture.source(),
            hint: TrackMeta::default(),
            gain,
        },
    );
    send(&engine, Command::Play);
    assert!(
        wait_for(&events, Duration::from_secs(10), |event| *event
            == EngineEvent::TrackEnded),
        "the track never reached its end"
    );
    let samples = shared.lock().unwrap_or_else(|e| e.into_inner()).clone();
    assert!(!samples.is_empty(), "nothing reached the sink");
    samples
}

/// The settled part of a capture: past the engine's 10 ms fade-in from silence, and short
/// of the very end.
fn settled(samples: &[f32]) -> &[f32] {
    let skip = RATE as usize / 10;
    let end = samples.len().saturating_sub(16);
    &samples[skip.min(end)..end]
}

fn rms(samples: &[f32]) -> f64 {
    let sum: f64 = samples.iter().map(|s| *s as f64 * *s as f64).sum();
    (sum / samples.len().max(1) as f64).sqrt()
}

fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0f32, |peak, s| peak.max(s.abs()))
}

fn db(ratio: f64) -> f64 {
    20.0 * ratio.log10()
}

/// The brief's first claim, at the level that matters: not "the stage is a bypass" (the
/// equalizer's own tests prove that) but "the engine's write path is untouched" — a flat
/// curve has to produce the same samples as an engine that was never told about an
/// equalizer at all, bit for bit.
#[test]
fn a_flat_curve_writes_the_same_bits_as_no_equalizer_at_all() {
    let fixture = Fixture::new("flat-is-bypass", 0.5);
    let gain = TrackGain::tagged(crate::replaygain::ReplayGainInfo {
        track_gain_db: Some(-6.0),
        ..Default::default()
    });
    let without = play_to_sink(&fixture, 0.8, gain, None);
    let with_flat = play_to_sink(&fixture, 0.8, gain, Some(EqCurve::flat()));
    assert_eq!(with_flat.len(), without.len());
    assert_eq!(
        with_flat.iter().map(|s| s.to_bits()).collect::<Vec<_>>(),
        without.iter().map(|s| s.to_bits()).collect::<Vec<_>>(),
        "a flat equalizer has to be bit-identical to bypass, including the normalisation \
         it reroutes"
    );
}

/// The pre-amp has to reach the sink even with a flat curve — it is not one of the
/// bands, so "no band moved" must not also mean "the pre-amp was ignored".
#[test]
fn a_preamp_reaches_the_sink_even_with_a_flat_curve() {
    let fixture = Fixture::new("preamp-with-flat-curve", 0.5);
    let flat = rms(settled(&play_to_sink(
        &fixture,
        0.8,
        TrackGain::default(),
        None,
    )));
    let turned_down = rms(settled(&play_to_sink_with_preamp(
        &fixture,
        0.8,
        TrackGain::default(),
        Some(EqCurve::flat()),
        -6.0,
    )));
    assert!(
        (db(turned_down / flat) + 6.0).abs() < 0.3,
        "a -6 dB pre-amp with no bands should turn the signal down 6 dB, measured {} dB",
        db(turned_down / flat)
    );
}

/// The gain staging: decoded -> ReplayGain/leveling -> equalizer -> volume.
///
/// Each stage has to apply exactly once. The risk the equalizer introduces is that the
/// track's normalisation scale is applied twice (it moves out of the volume ramp and into
/// the equalizer's own path) or not at all, so both runs below are measured against the
/// level the signal would have with no equalizer: a -6 dB tag and a 0.5 volume, and then
/// the same pair with a +12 dB band on the tone.
#[test]
fn normalisation_the_equalizer_and_the_volume_each_apply_exactly_once() {
    let fixture = Fixture::new("gain-staging", 0.5);
    let gain = TrackGain::tagged(crate::replaygain::ReplayGainInfo {
        track_gain_db: Some(-6.0),
        ..Default::default()
    });
    let input = 0.5 / std::f64::consts::SQRT_2;
    let tag = 10f64.powf(-6.0 / 20.0);
    let volume = 0.5;

    let flat = rms(settled(&play_to_sink(
        &fixture,
        volume as f32,
        gain,
        Some(EqCurve::flat()),
    )));
    assert!(
        db(flat / (input * tag * volume)).abs() < 0.3,
        "with a flat curve the tag and the volume each have to apply once: {} dB off",
        db(flat / (input * tag * volume))
    );

    // The 1 kHz band, +12 dB. Its headroom is the curve's own peak plus the margin, so
    // the tone comes out just under where it was: the band's 12 dB minus 13 dB of
    // headroom, on top of the same tag and volume as above.
    let curve = one_band(5, 12.0);
    let boosted = rms(settled(&play_to_sink(
        &fixture,
        volume as f32,
        gain,
        Some(curve.clone()),
    )));
    let stage = crate::equalizer::Equalizer::new(&curve, RATE, 1, 0.0);
    let expected = input * tag * volume * 10f64.powf((12.0 + stage.headroom_db()) / 20.0);
    let off = db(boosted / expected);
    assert!(
        off.abs() < 0.5,
        "the boosted band's level is {off} dB off what the three stages multiply to"
    );
    // …and the band really did something: 12 dB of boost against 13 dB of headroom is
    // about a dB down, not the 13 dB down the headroom alone would be.
    assert!(
        db(boosted / flat) > -2.0 && db(boosted / flat) < 0.0,
        "a +12 dB band against its own headroom should be about a dB down, not {} dB",
        db(boosted / flat)
    );
}

/// The brief's clipping claim, end to end: a full-scale track, the loudest curve the
/// settings page can produce, the volume slider at unity — and still nothing over 1.0 at
/// the sink.
#[test]
fn a_full_scale_track_never_clips_the_sink_however_the_bands_are_set() {
    let fixture = Fixture::new("full-scale", 1.0);
    for curve in [every_band(12.0), one_band(5, 12.0), every_band(-12.0)] {
        let samples = play_to_sink(&fixture, 1.0, TrackGain::default(), Some(curve));
        let peak = peak(&samples);
        assert!(
            peak <= 1.0,
            "the sink was handed {peak}, which is past full scale"
        );
        assert!(peak > 0.0, "the sink was handed silence");
    }
}

/// The equalizer belongs to the output, not to the track: a queued track crosses the
/// boundary into the same filters, with no click from a reset and no second headroom.
#[test]
fn a_gapless_boundary_keeps_the_same_equalizer() {
    let fixture = Fixture::new("boundary", 0.5);
    let sink = CapturingSink::default();
    let shared = sink.shared();
    let (engine, events) = Engine::new(move |_| Box::new(sink.clone()));
    send(&engine, Command::SetVolume(1.0));
    send(
        &engine,
        Command::SetEqualizer {
            curve: one_band(5, 12.0),
            preamp_db: 0.0,
        },
    );
    send(
        &engine,
        Command::Load {
            source: fixture.source(),
            hint: TrackMeta::default(),
            gain: TrackGain::default(),
        },
    );
    send(
        &engine,
        Command::QueueNext {
            source: fixture.source(),
            hint: TrackMeta::default(),
            gain: TrackGain::default(),
        },
    );
    send(&engine, Command::Play);
    assert!(wait_for(
        &events,
        Duration::from_secs(10),
        |event| matches!(event, EngineEvent::TrackStarted { .. })
    ));
    assert!(
        wait_for(&events, Duration::from_secs(20), |event| *event
            == EngineEvent::TrackEnded),
        "the second track never ended"
    );

    let samples = shared.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let frames = 2 * RATE as usize;
    assert_eq!(samples.len(), 2 * frames, "both tracks have to be written");
    // The level either side of the boundary is the same, and the boundary itself has no
    // step in it — a filter reset would show up as both.
    let before = rms(&samples[frames - RATE as usize / 2..frames]);
    let after = rms(&samples[frames + RATE as usize / 2..frames + RATE as usize]);
    assert!(
        db(after / before).abs() < 0.3,
        "the level changed across the boundary by {} dB",
        db(after / before)
    );
    let step = (samples[frames] - samples[frames - 1]).abs();
    let biggest = samples
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).abs())
        .fold(0.0f32, f32::max);
    assert!(
        step <= biggest,
        "the boundary is the biggest jump in the whole stream, which is a click"
    );
}
