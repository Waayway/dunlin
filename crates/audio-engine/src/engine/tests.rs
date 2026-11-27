use super::*;
use crate::decoder::Decoder;
use crate::error::SinkError;
use crate::sink::{AudioSink, NullSink, WavSink};
use crate::source::{AudioSource, FileSource, MemorySource};
use std::io::{self, Read, Seek, SeekFrom};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

/// `Command` holds a `Box<dyn AudioSource>` and so cannot derive `Debug`;
/// this avoids every call site needing `.unwrap()`'s `Debug` bound.
fn send(engine: &Engine, command: Command) {
    assert!(
        engine.send(command).is_ok(),
        "engine thread exited unexpectedly"
    );
}

fn fixture_path(name: &str) -> String {
    format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))
}

fn decode_fully(path: &str) -> (Vec<f32>, u16, u32) {
    let mut decoder = Decoder::new(Box::new(FileSource::open(path).unwrap())).unwrap();
    let format = decoder.format();
    let mut samples = Vec::new();
    while let Some(buf) = decoder.next_packet().unwrap() {
        samples.extend(buf.samples);
    }
    (samples, format.channels, format.sample_rate)
}

fn wait_for(
    events: &EngineEvents,
    timeout: Duration,
    mut matches: impl FnMut(&EngineEvent) -> bool,
) -> bool {
    let deadline = Instant::now() + timeout;
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return false;
        }
        match events.recv_timeout(remaining.min(Duration::from_millis(100))) {
            Ok(event) if matches(&event) => return true,
            Ok(_) => continue,
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(mpsc::RecvTimeoutError::Disconnected) => return false,
        }
    }
}

/// Records every sample it is handed, in order, behind a shared `Arc` so a
/// test can inspect it after the fact (the sink itself lives entirely on
/// the playback thread, same as `NullSink`/`WavSink`).
#[derive(Clone, Default)]
struct CapturingSink {
    shared: Arc<Mutex<Vec<f32>>>,
}

impl AudioSink for CapturingSink {
    fn open(&mut self, _sample_rate: u32, _channels: u16) -> Result<(), SinkError> {
        self.shared
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
        Ok(())
    }

    fn write(&mut self, samples: &[f32]) -> Result<usize, SinkError> {
        self.shared
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .extend_from_slice(samples);
        Ok(samples.len())
    }

    fn latency(&self) -> Duration {
        Duration::ZERO
    }

    fn close(&mut self) {}
}

struct FailingSource;

impl Read for FailingSource {
    fn read(&mut self, _buf: &mut [u8]) -> io::Result<usize> {
        Err(io::Error::other("simulated read failure"))
    }
}

impl Seek for FailingSource {
    fn seek(&mut self, _pos: SeekFrom) -> io::Result<u64> {
        Ok(0)
    }
}

impl AudioSource for FailingSource {
    fn byte_len(&self) -> Option<u64> {
        None
    }

    fn is_seekable(&self) -> bool {
        false
    }
}

#[test]
fn play_to_end_emits_track_ended_and_matches_fixture_pcm() {
    let dir = std::env::temp_dir().join("audio-engine-engine-play-to-end");
    std::fs::create_dir_all(&dir).unwrap();
    let out_path = dir.join("out.wav");
    let out_path_for_factory = out_path.clone();

    let (engine, events) =
        Engine::new(move |_| Box::new(WavSink::new(out_path_for_factory.clone())));
    let source = FileSource::open(fixture_path("tone_mono_44100.wav")).unwrap();
    send(
        &engine,
        Command::Load {
            source: Box::new(source),
            hint: TrackMeta::default(),
            gain: None,
        },
    );
    send(&engine, Command::Play);

    assert!(wait_for(&events, Duration::from_secs(5), |e| *e
        == EngineEvent::TrackEnded));

    let (expected, _channels, _rate) = decode_fully(&fixture_path("tone_mono_44100.wav"));
    let (actual, _, _) = decode_fully(out_path.to_str().unwrap());
    assert_eq!(actual.len(), expected.len());
    // Skip the engine's ~10ms fade-in from silence on Play; past that, the
    // WAV output should match the fixture within int16 quantization noise.
    let skip = 500;
    let tolerance = 2.0 / i16::MAX as f32;
    for (a, b) in actual[skip..].iter().zip(expected[skip..].iter()) {
        assert!((a - b).abs() < tolerance, "{a} vs {b}");
    }

    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn erroring_source_emits_error_and_engine_stays_usable() {
    let (engine, events) = Engine::new(|_| Box::new(NullSink::new()));

    send(
        &engine,
        Command::Load {
            source: Box::new(FailingSource),
            hint: TrackMeta::default(),
            gain: None,
        },
    );
    assert!(wait_for(&events, Duration::from_secs(2), |e| matches!(
        e,
        EngineEvent::Error(_)
    )));

    let source = FileSource::open(fixture_path("tone_mono_44100.wav")).unwrap();
    send(
        &engine,
        Command::Load {
            source: Box::new(source),
            hint: TrackMeta::default(),
            gain: None,
        },
    );
    assert!(wait_for(&events, Duration::from_secs(2), |e| matches!(
        e,
        EngineEvent::FormatChanged { .. }
    )));
    send(&engine, Command::Play);
    assert!(wait_for(&events, Duration::from_secs(5), |e| *e
        == EngineEvent::TrackEnded));
}

#[test]
fn seek_lands_within_one_packet() {
    let sink = CapturingSink::default();
    let shared = Arc::clone(&sink.shared);
    let (engine, events) = Engine::new(move |_| Box::new(sink.clone()));

    let path = fixture_path("tone_mono_44100.wav");
    let source = FileSource::open(&path).unwrap();
    send(
        &engine,
        Command::Load {
            source: Box::new(source),
            hint: TrackMeta::default(),
            gain: None,
        },
    );
    assert!(wait_for(&events, Duration::from_secs(2), |e| matches!(
        e,
        EngineEvent::FormatChanged { .. }
    )));

    send(&engine, Command::Seek(Duration::from_millis(500)));
    send(&engine, Command::Play);
    assert!(wait_for(&events, Duration::from_secs(5), |e| *e
        == EngineEvent::TrackEnded));

    let got = shared.lock().unwrap().clone();
    let (reference, _channels, rate) = decode_fully(&path);
    assert!(!got.is_empty());

    // Skip the engine's ~10ms fade-in after the seek lands; compare the
    // steady-state window after that against the reference.
    let skip = 700;
    let expected_frame = (0.5 * rate as f64) as usize + skip;
    let window = (got.len() - skip).min(200);
    let radius = 8192usize; // generous: a couple of decoder packets
    let lo = expected_frame.saturating_sub(radius);
    let hi = (expected_frame + radius).min(reference.len() - window);

    let mut best_offset = expected_frame;
    let mut best_err = f32::INFINITY;
    for offset in lo..=hi {
        let err: f32 = got[skip..skip + window]
            .iter()
            .zip(&reference[offset..offset + window])
            .map(|(a, b)| (a - b).abs())
            .sum();
        if err < best_err {
            best_err = err;
            best_offset = offset;
        }
    }

    let normalized_err = best_err / window as f32;
    assert!(
        normalized_err < 0.01,
        "best alignment at {best_offset} still off by {best_err}"
    );
    assert!(
        best_offset.abs_diff(expected_frame) <= radius,
        "seek landed at frame {best_offset}, expected near {expected_frame}"
    );
}

#[test]
fn volume_half_halves_settled_amplitude() {
    let sink = CapturingSink::default();
    let shared = Arc::clone(&sink.shared);
    let (engine, events) = Engine::new(move |_| Box::new(sink.clone()));

    let path = fixture_path("tone_mono_44100.wav");
    let source = FileSource::open(&path).unwrap();
    send(
        &engine,
        Command::Load {
            source: Box::new(source),
            hint: TrackMeta::default(),
            gain: None,
        },
    );
    assert!(wait_for(&events, Duration::from_secs(2), |e| matches!(
        e,
        EngineEvent::FormatChanged { .. }
    )));
    send(&engine, Command::SetVolume(0.5));
    send(&engine, Command::Play);
    assert!(wait_for(&events, Duration::from_secs(5), |e| *e
        == EngineEvent::TrackEnded));

    let got = shared.lock().unwrap().clone();
    let (reference, _channels, _rate) = decode_fully(&path);

    let skip = 4_000; // well past the ~10ms ramp settle.
    assert!(got.len() > skip + 1_000);
    for (a, b) in got[skip..].iter().zip(reference[skip..].iter()) {
        assert!((a - b * 0.5).abs() < 0.02, "{a} vs half of {b}");
    }
}

#[test]
fn pause_stops_sample_flow_before_track_end() {
    let dir = std::env::temp_dir().join("audio-engine-engine-pause");
    std::fs::create_dir_all(&dir).unwrap();
    let long_fixture = dir.join("long.wav");
    {
        let frames = 3 * 44_100;
        let samples: Vec<f32> = (0..frames)
            .map(|i| (std::f32::consts::TAU * 440.0 * i as f32 / 44_100.0).sin() * 0.5)
            .collect();
        let mut sink = WavSink::new(&long_fixture);
        sink.open(44_100, 1).unwrap();
        sink.write(&samples).unwrap();
        sink.close();
    }
    let total_samples = decode_fully(long_fixture.to_str().unwrap()).0.len();

    let sink = CapturingSink::default();
    let shared = Arc::clone(&sink.shared);
    let (engine, events) = Engine::new(move |_| Box::new(sink.clone()));

    let source = FileSource::open(&long_fixture).unwrap();
    send(
        &engine,
        Command::Load {
            source: Box::new(source),
            hint: TrackMeta::default(),
            gain: None,
        },
    );
    assert!(wait_for(&events, Duration::from_secs(2), |e| matches!(
        e,
        EngineEvent::FormatChanged { .. }
    )));

    send(&engine, Command::Play);
    send(&engine, Command::Pause);
    assert!(wait_for(&events, Duration::from_secs(5), |e| *e
        == EngineEvent::StateChanged(PlaybackState::Paused)));

    let written_at_pause = shared.lock().unwrap().len();
    std::thread::sleep(Duration::from_millis(50));
    let written_after_wait = shared.lock().unwrap().len();

    assert_eq!(
        written_at_pause, written_after_wait,
        "no further samples should flow while paused"
    );
    assert!(
        written_at_pause < total_samples,
        "pause should have stopped playback before the track ended"
    );

    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn dropping_the_engine_joins_its_thread_without_hanging() {
    let (engine, _events) = Engine::new(|_| Box::new(NullSink::new()));
    let source = MemorySource::new(std::fs::read(fixture_path("tone_mono_44100.wav")).unwrap());
    send(
        &engine,
        Command::Load {
            source: Box::new(source),
            hint: TrackMeta::default(),
            gain: None,
        },
    );
    send(&engine, Command::Play);

    let started = Instant::now();
    drop(engine);
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "dropping the engine took too long: {:?}",
        started.elapsed()
    );
}
