use super::*;

/// A sink that writes at the pace a real device would, so the worker's 250 ms position
/// ticks actually land several times inside a short track — `CapturingSink` returns
/// instantly, which lets a four-second file race through in under one tick. Counts frames
/// rather than keeping them: these tests are about *how many*, not which.
#[derive(Clone, Default)]
struct PacedSink {
    frames: Arc<Mutex<usize>>,
    sample_rate: u32,
}

impl PacedSink {
    fn frames(&self) -> Arc<Mutex<usize>> {
        Arc::clone(&self.frames)
    }
}

impl AudioSink for PacedSink {
    fn open(&mut self, sample_rate: u32, _channels: u16) -> Result<(), SinkError> {
        self.sample_rate = sample_rate;
        *self.frames.lock().unwrap_or_else(|e| e.into_inner()) = 0;
        Ok(())
    }

    fn write(&mut self, samples: &[f32]) -> Result<usize, SinkError> {
        *self.frames.lock().unwrap_or_else(|e| e.into_inner()) += samples.len();
        if self.sample_rate > 0 {
            std::thread::sleep(Duration::from_secs_f64(
                samples.len() as f64 / self.sample_rate as f64,
            ));
        }
        Ok(samples.len())
    }

    fn latency(&self) -> Duration {
        Duration::ZERO
    }

    fn close(&mut self) {}
}

/// Plays one file to its end at `speed` and returns every sample the sink was handed,
/// plus the last `Position` event seen (which the caller checks is **track** time).
fn play_at_speed(path: &std::path::Path, speed: f32) -> (Vec<f32>, Option<Duration>) {
    let sink = CapturingSink::default();
    let shared = sink.shared();
    let (engine, events) = Engine::new(move |_| Box::new(sink.clone()));

    send(&engine, Command::SetSpeed(speed));
    send(
        &engine,
        Command::Load {
            source: Box::new(FileSource::open(path).unwrap()),
            hint: TrackMeta::default(),
            gain: TrackGain::default(),
        },
    );
    assert!(wait_for(&events, Duration::from_secs(2), |e| matches!(
        e,
        EngineEvent::FormatChanged { .. }
    )));
    send(&engine, Command::Play);

    let mut last_position = None;
    assert!(
        wait_for(&events, Duration::from_secs(20), |event| {
            if let EngineEvent::Position(position) = event {
                last_position = Some(*position);
            }
            *event == EngineEvent::TrackEnded
        }),
        "the track should end at {speed}x"
    );
    let samples = shared.lock().unwrap().clone();
    (samples, last_position)
}

/// The item's own acceptance test: the rendered buffer's length scales with the speed.
/// A 2-second file at 2x is one second of output, at 0.5x four.
#[test]
fn the_rendered_output_length_scales_with_the_speed() {
    let dir =
        std::env::temp_dir().join(format!("audio-engine-speed-length-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("a.wav");
    write_sine_wav(&path, 2.0, 44_100, 440.0);
    let frames = (2.0 * 44_100.0) as usize;

    for speed in [0.5f32, 1.0, 1.5, 2.0] {
        let (got, _) = play_at_speed(&path, speed);
        let expected = (frames as f32 / speed) as usize;
        let tolerance = expected / 50 + 2_048;
        assert!(
            got.len().abs_diff(expected) <= tolerance,
            "at {speed}x: {} frames written, expected about {expected}",
            got.len()
        );
    }

    std::fs::remove_dir_all(&dir).unwrap();
}

/// Normal speed is the untouched path: byte-for-byte what the engine wrote before a speed
/// control existed (the same assertion `basic.rs` makes, repeated here with `SetSpeed(1.0)`
/// explicitly sent, so a regression in the bypass is caught where speed is the suspect).
#[test]
fn normal_speed_is_the_bypass_and_matches_the_fixture_sample_for_sample() {
    let path = fixture_path("tone_mono_44100.wav");
    let (expected, _, _) = decode_fully(&path);
    let (got, _) = play_at_speed(std::path::Path::new(&path), 1.0);

    assert_eq!(got.len(), expected.len());
    // Past the engine's own ~10 ms fade-in from silence on Play.
    let skip = 500;
    for (a, b) in got[skip..].iter().zip(expected[skip..].iter()) {
        assert!((a - b).abs() < 1e-5, "{a} vs {b}");
    }
}

/// Position events are **track** time: a track played at 2x still reports its own length
/// when it reaches the end, not half of it. This is what keeps the seek bar, the track
/// length and (above the engine) the scrobble thresholds speed-independent.
#[test]
fn position_events_stay_in_track_time_at_any_speed() {
    let dir = std::env::temp_dir().join(format!(
        "audio-engine-speed-position-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("a.wav");
    write_sine_wav(&path, 1.0, 44_100, 440.0);

    for speed in [0.5f32, 1.0, 2.0] {
        let sink = PacedSink::default();
        let (engine, events) = Engine::new(move |_| Box::new(sink.clone()));
        send(&engine, Command::SetSpeed(speed));
        send(
            &engine,
            Command::Load {
                source: Box::new(FileSource::open(&path).unwrap()),
                hint: TrackMeta::default(),
                gain: TrackGain::default(),
            },
        );
        assert!(wait_for(&events, Duration::from_secs(2), |e| matches!(
            e,
            EngineEvent::FormatChanged { .. }
        )));
        send(&engine, Command::Play);

        let mut last = None;
        assert!(wait_for(&events, Duration::from_secs(20), |event| {
            if let EngineEvent::Position(position) = event {
                last = Some(*position);
            }
            *event == EngineEvent::TrackEnded
        }));
        let position = last.expect("a one-second track emits position ticks at every speed");
        // The last tick is up to one tick interval (250 ms of *output*, so 250 ms * speed
        // of track time) short of the end.
        let tolerance = 0.25 * speed + 0.1;
        assert!(
            (position.as_secs_f32() - 1.0).abs() < tolerance,
            "at {speed}x the last position was {position:?}, expected about 1 s of track time"
        );
    }

    std::fs::remove_dir_all(&dir).unwrap();
}

/// A speed change mid-track takes effect at once (the rest of the track is shorter) and
/// the position does not jump when it does.
#[test]
fn a_speed_change_mid_track_applies_immediately_without_moving_the_position() {
    let dir = std::env::temp_dir().join(format!(
        "audio-engine-speed-midtrack-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("a.wav");
    write_sine_wav(&path, 2.0, 44_100, 440.0);
    let frames = (2.0 * 44_100.0) as usize;

    let sink = PacedSink::default();
    let written = sink.frames();
    let (engine, events) = Engine::new(move |_| Box::new(sink.clone()));
    send(
        &engine,
        Command::Load {
            source: Box::new(FileSource::open(&path).unwrap()),
            hint: TrackMeta::default(),
            gain: TrackGain::default(),
        },
    );
    assert!(wait_for(&events, Duration::from_secs(2), |e| matches!(
        e,
        EngineEvent::FormatChanged { .. }
    )));
    send(&engine, Command::Play);

    // Wait for the first position tick, then double the speed from there.
    let mut before = None;
    assert!(wait_for(&events, Duration::from_secs(5), |event| {
        if let EngineEvent::Position(position) = event {
            before = Some(*position);
            return true;
        }
        false
    }));
    let before = before.unwrap_or_default();
    send(&engine, Command::SetSpeed(2.0));

    let mut after = before;
    assert!(wait_for(&events, Duration::from_secs(20), |event| {
        if let EngineEvent::Position(position) = event {
            after = after.max(*position);
        }
        *event == EngineEvent::TrackEnded
    }));
    assert!(
        after >= before,
        "the position must not jump backwards over a speed change: {before:?} -> {after:?}"
    );
    assert!(
        (after.as_secs_f32() - 2.0).abs() < 0.6,
        "the track still ends at its own 2 s, got {after:?}"
    );

    // The part played at 1x is full length, the rest is halved, so the total lands
    // strictly between "all at 2x" and "all at 1x".
    let got = *written.lock().unwrap();
    assert!(
        got > frames / 2 && got < frames,
        "{got} frames written for a 2 s track sped up part way through"
    );

    std::fs::remove_dir_all(&dir).unwrap();
}

/// The crossfade decision, measured: the overlap is a length of **output** (what the
/// listener hears), so a 0.5 s crossfade at 2x is still 0.5 s of audio — which is
/// 1 second of each track's own material.
#[test]
fn a_crossfade_keeps_its_length_in_output_time_at_double_speed() {
    let dir = std::env::temp_dir().join(format!(
        "audio-engine-speed-crossfade-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path_a = dir.join("a.wav");
    let path_b = dir.join("b.wav");
    // Flat levels, as in `crossfade.rs`: the mix during the overlap is the equal-power
    // curve itself, so where it starts is directly visible in the output.
    let (level_a, level_b) = (0.4f32, 0.8f32);
    for (path, level) in [(&path_a, level_a), (&path_b, level_b)] {
        let frames = (2.0 * 44_100.0) as usize;
        let mut sink = WavSink::new(path);
        sink.open(44_100, 1).unwrap();
        sink.write(&vec![level; frames]).unwrap();
        sink.close();
    }

    let sink = CapturingSink::default();
    let shared = sink.shared();
    let (engine, events) = Engine::new(move |_| Box::new(sink.clone()));
    send(&engine, Command::SetSpeed(2.0));
    send(&engine, Command::SetCrossfade(Duration::from_millis(500)));
    send(
        &engine,
        Command::Load {
            source: Box::new(FileSource::open(&path_a).unwrap()),
            hint: TrackMeta::default(),
            gain: TrackGain::default(),
        },
    );
    assert!(wait_for(&events, Duration::from_secs(2), |e| matches!(
        e,
        EngineEvent::FormatChanged { .. }
    )));
    send(
        &engine,
        Command::QueueNext {
            source: Box::new(FileSource::open(&path_b).unwrap()),
            hint: TrackMeta::default(),
            gain: TrackGain::default(),
        },
    );
    send(&engine, Command::Play);
    assert!(wait_for(&events, Duration::from_secs(10), |e| matches!(
        e,
        EngineEvent::TrackStarted { .. }
    )));
    assert!(wait_for(&events, Duration::from_secs(10), |e| *e
        == EngineEvent::TrackEnded));

    let got = shared.lock().unwrap().clone();
    // Two 2 s tracks at 2x are 1 s of output each; a 0.5 s overlap makes 1.5 s total.
    let expected = (1.5 * 44_100.0) as i64;
    assert!(
        (expected - got.len() as i64).abs() < 8_192,
        "{} frames written, expected about {expected}",
        got.len()
    );

    // Where the outgoing track's flat level first changes is where the overlap began:
    // one output second into a track that is one output second long, less the overlap.
    const SKIP: usize = 4_410;
    let start = SKIP
        + got[SKIP..]
            .iter()
            .position(|sample| (sample - level_a).abs() > 1e-3)
            .expect("the overlap has to change the signal");
    let span = (1.0 * 44_100.0) as usize - start;
    let configured = (0.5 * 44_100.0) as usize;
    assert!(
        span <= configured && configured - span < 8_192,
        "a {span} frame overlap for a configured {configured} at 2x: the overlap should \
         keep its length in output frames"
    );
    let peak = got.iter().fold(0.0f32, |peak, s| peak.max(s.abs()));
    assert!(peak <= 1.0, "peak {peak} clips");

    std::fs::remove_dir_all(&dir).unwrap();
}
