//! A device that refuses the track's own sample rate: what a Mac's default output did after it
//! moved to another device (`Sample rate 44100 Hz is not supported`, three tracks in a row, then
//! silence). The sink tells the engine which rates it runs; the engine resamples to one of them.

use super::*;
use crate::rates::RateSet;

/// An output that, like a CoreAudio device, rejects any rate outside what it lists, and
/// records what it was opened at and how much it was given.
#[derive(Clone)]
struct RateLimitedSink {
    runs: Vec<(u32, u32)>,
    /// Whether the sink tells the engine its rates (the default trait method says nothing).
    reports_rates: bool,
    opened: Arc<Mutex<Vec<u32>>>,
    samples: Arc<Mutex<usize>>,
}

impl RateLimitedSink {
    fn new(runs: &[(u32, u32)], reports_rates: bool) -> Self {
        Self {
            runs: runs.to_vec(),
            reports_rates,
            opened: Arc::default(),
            samples: Arc::default(),
        }
    }

    fn supports(&self, rate: u32) -> bool {
        self.runs.iter().any(|&(lo, hi)| (lo..=hi).contains(&rate))
    }
}

impl AudioSink for RateLimitedSink {
    fn supported_rates(&mut self, _channels: u16) -> Option<RateSet> {
        self.reports_rates
            .then(|| RateSet::new(self.runs.iter().copied()))
            .flatten()
    }

    fn open(&mut self, sample_rate: u32, _channels: u16) -> Result<(), SinkError> {
        if !self.supports(sample_rate) {
            return Err(SinkError::Device(format!(
                "Sample rate {sample_rate} Hz is not supported"
            )));
        }
        self.opened
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(sample_rate);
        Ok(())
    }

    fn write(&mut self, samples: &[f32]) -> Result<usize, SinkError> {
        *self.samples.lock().unwrap_or_else(|e| e.into_inner()) += samples.len();
        Ok(samples.len())
    }

    fn latency(&self) -> Duration {
        Duration::ZERO
    }

    fn close(&mut self) {}
}

/// Plays `tone_mono_44100.wav` through `sink`, returning every event up to the end of the track.
fn play_fixture_through(sink: RateLimitedSink) -> Vec<EngineEvent> {
    let (engine, events) = Engine::new(move |_| Box::new(sink.clone()));
    let source = FileSource::open(fixture_path("tone_mono_44100.wav")).unwrap();
    send(
        &engine,
        Command::Load {
            source: Box::new(source),
            hint: TrackMeta::default(),
            gain: TrackGain::default(),
        },
    );
    send(&engine, Command::Play);

    let mut seen = Vec::new();
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        match events.recv_timeout(Duration::from_millis(100)) {
            Ok(event) => {
                let done = matches!(event, EngineEvent::TrackEnded | EngineEvent::Error(_));
                seen.push(event);
                if done {
                    break;
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
    seen
}

#[test]
fn a_48k_only_device_plays_a_44k_track_resampled() {
    let sink = RateLimitedSink::new(&[(48_000, 48_000)], true);
    let opened = Arc::clone(&sink.opened);
    let samples = Arc::clone(&sink.samples);

    let seen = play_fixture_through(sink);

    assert!(
        !seen.iter().any(|e| matches!(e, EngineEvent::Error(_))),
        "no error expected, got {seen:?}"
    );
    assert!(
        seen.contains(&EngineEvent::TrackEnded),
        "the track plays to its end"
    );
    assert_eq!(
        *opened.lock().unwrap(),
        vec![48_000],
        "opened at the device's rate"
    );

    // The track is 44.1 kHz mono; at 48 kHz it is 48/44.1 times as many frames.
    let (source, _, rate) = decode_fully(&fixture_path("tone_mono_44100.wav"));
    assert_eq!(rate, 44_100);
    let expected = source.len() as f64 * 48_000.0 / 44_100.0;
    let written = *samples.lock().unwrap() as f64;
    assert!(
        (written - expected).abs() / expected < 0.02,
        "wrote {written} samples, expected about {expected}"
    );
}

#[test]
fn a_device_that_runs_the_tracks_own_rate_is_left_alone() {
    let sink = RateLimitedSink::new(&[(44_100, 48_000)], true);
    let opened = Arc::clone(&sink.opened);

    let seen = play_fixture_through(sink);

    assert!(seen.contains(&EngineEvent::TrackEnded));
    assert_eq!(
        *opened.lock().unwrap(),
        vec![44_100],
        "no needless resampling"
    );
}

#[test]
fn a_sink_that_does_not_report_its_rates_still_fails_as_it_always_did() {
    // The default `supported_rates` is `None`: the engine cannot know, asks for the track's
    // rate, and the device's refusal is reported, not hidden.
    let sink = RateLimitedSink::new(&[(48_000, 48_000)], false);

    let seen = play_fixture_through(sink);

    assert!(
        seen.iter().any(|e| matches!(
            e,
            EngineEvent::Error(message) if message.contains("not supported")
        )),
        "got {seen:?}"
    );
}

/// The app re-sends every setting whenever one changes, so `SetDevice` arrives with the
/// device the engine already has, many times a second while an equalizer point is dragged.
/// Each one used to close the output and open a new one, which is audible as dropouts.
#[test]
fn setting_the_device_it_already_has_does_not_rebuild_the_output() {
    use std::sync::atomic::{AtomicUsize, Ordering};

    let builds = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&builds);
    let (engine, _events) = Engine::new(move |_| {
        counter.fetch_add(1, Ordering::SeqCst);
        Box::new(crate::sink::NullSink::new())
    });
    let wait_for_builds = |expected: usize| {
        let deadline = Instant::now() + Duration::from_secs(3);
        while builds.load(Ordering::SeqCst) != expected && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    wait_for_builds(1);

    for device in [None, None, None, Some("b"), Some("b"), None] {
        send(&engine, Command::SetDevice(device.map(str::to_owned)));
    }
    wait_for_builds(3);
    // Give a wrongly rebuilt output time to show up before judging the count.
    std::thread::sleep(Duration::from_millis(200));

    assert_eq!(
        builds.load(Ordering::SeqCst),
        3,
        "initial + switch to b + back to default; repeats rebuild nothing"
    );
}
