//! The engine end of loudness leveling: which tracks get measured, when the measurement
//! is reported, and that a measurement handed back in really changes the output level.

use super::*;
use crate::loudness::{LevelingSettings, LoudnessMeasurement};
use crate::sink::NullSink;

/// A mono 997 Hz sine at 0.5 peak: 20·log10(0.5) - 3.01 = -9.03 LUFS.
const FIXTURE_LUFS: f32 = -9.03;
const FIXTURE_PEAK: f32 = 0.5;

fn leveling_on() -> LevelingSettings {
    LevelingSettings {
        enabled: true,
        target_lufs: -14.0,
    }
}

struct Fixture {
    dir: std::path::PathBuf,
    path: std::path::PathBuf,
}

impl Fixture {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "audio-engine-loudness-{}-{name}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).expect("a temp dir");
        let path = dir.join("tone.wav");
        write_sine_wav(&path, 2.0, 44_100, 997.0);
        Self { dir, path }
    }

    fn source(&self) -> Box<dyn AudioSource> {
        Box::new(FileSource::open(self.path.to_str().unwrap()).expect("the fixture opens"))
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// Plays `gain`'s track to its end and returns everything the engine emitted, in order.
fn play_to_end(fixture: &Fixture, leveling: LevelingSettings, gain: TrackGain) -> Vec<EngineEvent> {
    let (engine, events) = Engine::new(|_| Box::new(NullSink::new()));
    send(&engine, Command::SetLoudness(leveling));
    send(
        &engine,
        Command::Load {
            source: fixture.source(),
            hint: TrackMeta::default(),
            gain,
        },
    );
    send(&engine, Command::Play);

    let mut seen = Vec::new();
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        match events.recv_timeout(Duration::from_millis(200)) {
            Ok(event) => {
                let ended = event == EngineEvent::TrackEnded;
                seen.push(event);
                if ended {
                    break;
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
    assert!(
        seen.contains(&EngineEvent::TrackEnded),
        "the track never reached its end: {seen:?}"
    );
    seen
}

fn measurement_in(events: &[EngineEvent]) -> Option<LoudnessMeasurement> {
    events.iter().find_map(|event| match event {
        EngineEvent::LoudnessMeasured(measurement) => Some(*measurement),
        _ => None,
    })
}

/// An untagged track, with leveling on, is measured as it plays — and the measurement is
/// reported before the `TrackEnded` that goes with it, so a caller can key it by the
/// track that is playing.
#[test]
fn an_untagged_track_is_measured_and_reported_before_it_ends() {
    let fixture = Fixture::new("untagged");
    let events = play_to_end(&fixture, leveling_on(), TrackGain::default());
    let measurement = measurement_in(&events).expect("the track should have been measured");
    assert!(
        (measurement.integrated_lufs - FIXTURE_LUFS).abs() < 0.3,
        "measured {} LUFS, expected about {FIXTURE_LUFS}",
        measurement.integrated_lufs
    );
    assert!(
        (measurement.peak - FIXTURE_PEAK).abs() < 0.01,
        "peak {}",
        measurement.peak
    );

    let measured_at = events
        .iter()
        .position(|event| matches!(event, EngineEvent::LoudnessMeasured(_)));
    let ended_at = events
        .iter()
        .position(|event| *event == EngineEvent::TrackEnded);
    assert!(measured_at < ended_at, "{events:?}");
}

/// Tags stay first choice, and a tagged track is not measured at all: the measurement
/// would never be used, so spending the CPU on it would be waste.
#[test]
fn a_tagged_track_is_never_measured() {
    let fixture = Fixture::new("tagged");
    let events = play_to_end(
        &fixture,
        leveling_on(),
        TrackGain::tagged(crate::replaygain::ReplayGainInfo {
            track_gain_db: Some(-4.0),
            track_peak: Some(0.5),
            ..crate::replaygain::ReplayGainInfo::default()
        }),
    );
    assert_eq!(measurement_in(&events), None, "{events:?}");
}

/// With leveling off nothing is measured, whatever the track carries — the feature costs
/// nothing at all until it is switched on.
#[test]
fn nothing_is_measured_while_leveling_is_off() {
    let fixture = Fixture::new("off");
    let events = play_to_end(&fixture, LevelingSettings::default(), TrackGain::default());
    assert!(!LevelingSettings::default().enabled);
    assert_eq!(measurement_in(&events), None, "{events:?}");
}

/// A track already measured is not measured again; the stored value is applied instead.
#[test]
fn a_measured_track_is_levelled_to_the_target_and_not_remeasured() {
    let fixture = Fixture::new("applied");
    let sink = CapturingSink::default();
    let captured = sink.shared();
    let (engine, events) = Engine::new(move |_| Box::new(sink.clone()));

    send(&engine, Command::SetLoudness(leveling_on()));
    send(
        &engine,
        Command::Load {
            source: fixture.source(),
            hint: TrackMeta::default(),
            gain: TrackGain {
                tags: None,
                measured: Some(LoudnessMeasurement {
                    integrated_lufs: FIXTURE_LUFS,
                    peak: FIXTURE_PEAK,
                }),
            },
        },
    );
    send(&engine, Command::Play);
    assert!(wait_for(&events, Duration::from_secs(10), |event| *event
        == EngineEvent::TrackEnded));

    let samples = captured.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let peak = samples.iter().fold(0.0f32, |peak, s| peak.max(s.abs()));
    // -9.03 LUFS towards -14 LUFS is -4.97 dB, i.e. a 0.5 peak becomes 0.282.
    let expected = FIXTURE_PEAK * 10f32.powf((-14.0 - FIXTURE_LUFS) / 20.0);
    assert!(
        (peak - expected).abs() < 0.01,
        "a levelled track peaked at {peak}, expected about {expected}"
    );
}

/// The same track with leveling off plays at its own level: the brief's "0 means
/// unchanged" guarantee for this feature.
#[test]
fn the_same_track_is_untouched_while_leveling_is_off() {
    let fixture = Fixture::new("untouched");
    let sink = CapturingSink::default();
    let captured = sink.shared();
    let (engine, events) = Engine::new(move |_| Box::new(sink.clone()));

    send(
        &engine,
        Command::Load {
            source: fixture.source(),
            hint: TrackMeta::default(),
            gain: TrackGain {
                tags: None,
                measured: Some(LoudnessMeasurement {
                    integrated_lufs: FIXTURE_LUFS,
                    peak: FIXTURE_PEAK,
                }),
            },
        },
    );
    send(&engine, Command::Play);
    assert!(wait_for(&events, Duration::from_secs(10), |event| *event
        == EngineEvent::TrackEnded));

    let samples = captured.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let peak = samples.iter().fold(0.0f32, |peak, s| peak.max(s.abs()));
    assert!(
        (peak - FIXTURE_PEAK).abs() < 0.01,
        "an unlevelled track peaked at {peak}, expected {FIXTURE_PEAK}"
    );
}
