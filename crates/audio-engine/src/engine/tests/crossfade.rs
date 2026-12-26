use super::*;

/// A track whose every sample is `level`: the mixed output during an overlap is then the
/// equal-power curve itself, so the test can check the ramp shape to the sample instead of
/// measuring a sine's energy through a window.
fn write_level_wav(path: &std::path::Path, seconds: f32, sample_rate: u32, level: f32) {
    let frames = (seconds * sample_rate as f32) as usize;
    let samples = vec![level; frames];
    let mut sink = WavSink::new(path);
    sink.open(sample_rate, 1).unwrap();
    sink.write(&samples).unwrap();
    sink.close();
}

/// `Load` + `QueueNext` + `Play` for two mono files at one rate, with `crossfade` set
/// first. Returns everything the sink was handed, once the second track has ended.
fn play_pair(
    sink: CapturingSink,
    path_a: &std::path::Path,
    path_b: &std::path::Path,
    crossfade: Duration,
) -> Vec<f32> {
    let shared = sink.shared();
    let (engine, events) = Engine::new(move |_| Box::new(sink.clone()));

    send(&engine, Command::SetCrossfade(crossfade));
    send(
        &engine,
        Command::Load {
            source: Box::new(FileSource::open(path_a).unwrap()),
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
            source: Box::new(FileSource::open(path_b).unwrap()),
            hint: TrackMeta {
                title: Some("b".to_string()),
                duration_hint: None,
            },
            gain: TrackGain::default(),
        },
    );
    send(&engine, Command::Play);
    assert!(
        wait_for(&events, Duration::from_secs(5), |e| matches!(
            e,
            EngineEvent::TrackStarted { .. }
        )),
        "the queued track should start"
    );
    assert!(
        wait_for(&events, Duration::from_secs(5), |e| *e
            == EngineEvent::TrackEnded),
        "the queued track should end"
    );
    shared.lock().unwrap().clone()
}

/// The first frame that is no longer the outgoing track's own flat level: where the
/// overlap began. Which packet that lands in depends on the decoder's packet size, so
/// every assertion about the ramp is relative to it rather than to a fixed frame number.
fn overlap_start(samples: &[f32], level: f32) -> usize {
    // Past the engine's own 10ms fade-in from silence on `Play`, which is also a
    // deviation from the flat level.
    const SKIP: usize = 4_410;
    SKIP + samples[SKIP..]
        .iter()
        .position(|sample| (sample - level).abs() > 1e-3)
        .expect("the overlap has to change the signal")
}

#[test]
fn an_overlap_follows_the_equal_power_curve_and_never_clips() {
    let dir = std::env::temp_dir().join(format!(
        "audio-engine-crossfade-curve-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path_a = dir.join("a.wav");
    let path_b = dir.join("b.wav");
    // Two flat levels, deliberately different, so the fade-out and the fade-in can be
    // told apart in the mix: out = 0.4*cos(t) + 0.8*sin(t).
    let (level_a, level_b) = (0.4, 0.8);
    write_level_wav(&path_a, 1.0, 44_100, level_a);
    write_level_wav(&path_b, 1.0, 44_100, level_b);

    let got = play_pair(
        CapturingSink::default(),
        &path_a,
        &path_b,
        Duration::from_millis(500),
    );

    // 1 s + 1 s with a 0.5 s overlap is 1.5 s of output, give or take which decoder
    // packet the overlap started in.
    let expected = (1.5 * 44_100.0) as i64;
    assert!(
        (expected - got.len() as i64).abs() < 8_192,
        "{} frames written, expected about {expected}",
        got.len()
    );

    // The overlap runs from wherever it was triggered (a decoder packet boundary, so a
    // little short of the configured 0.5 s) to the end of track a's own audio — one
    // second in, since every frame up to there has been written.
    let start = overlap_start(&got, level_a);
    let span = (1.0 * 44_100.0) as usize - start;
    let configured = (0.5 * 44_100.0) as usize;
    assert!(
        span <= configured && configured - span < 4_096,
        "a {span} frame overlap for a configured {configured}: more than one packet short"
    );

    // The curve itself, sampled across the whole overlap.
    for step in 1..=19 {
        let offset = span * step / 20;
        let progress = offset as f32 / span as f32;
        let angle = progress * std::f32::consts::FRAC_PI_2;
        let want = level_a * angle.cos() + level_b * angle.sin();
        let got = got[start + offset];
        assert!(
            (got - want).abs() < 0.01,
            "at {progress} of the overlap: {got} vs {want}"
        );
    }

    // Equal-power ramps sum above either input on the way across (+3 dB for two
    // identical signals); with these levels the peak is 0.89, and nothing clips.
    let peak = got.iter().fold(0.0f32, |peak, s| peak.max(s.abs()));
    assert!(peak <= 1.0, "peak {peak} clips");
    assert!(
        peak > level_b,
        "the mix should rise above either track alone"
    );

    // After the overlap only the incoming track is left, at its own full level.
    let after = start + span + 1_000;
    assert!((got[after] - level_b).abs() < 1e-3, "{}", got[after]);

    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_energy_envelope_of_two_sines_stays_flat_across_the_overlap() {
    let dir = std::env::temp_dir().join(format!(
        "audio-engine-crossfade-energy-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path_a = dir.join("a.wav");
    let path_b = dir.join("b.wav");
    // Two unrelated tones at the same amplitude: the case equal-power ramps exist for.
    write_sine_wav(&path_a, 1.0, 44_100, 440.0);
    write_sine_wav(&path_b, 1.0, 44_100, 660.0);

    let got = play_pair(
        CapturingSink::default(),
        &path_a,
        &path_b,
        Duration::from_millis(500),
    );

    let rms =
        |window: &[f32]| (window.iter().map(|s| s * s).sum::<f32>() / window.len() as f32).sqrt();
    let before = rms(&got[4_410..8_820]); // track a alone, past the fade-in from silence

    // The overlap is the last 0.5 s of track a, i.e. output frames 22_050..44_100 — a
    // little later at its start, since it is triggered on a decoder packet boundary. The
    // window below stays inside it at both ends without having to detect it: every
    // measurement is of the *mix*, which is the point.
    let (first, last) = (24_600, 41_000);
    for step in 0..=9 {
        let at = first + (last - first) * step / 10;
        let level = rms(&got[at..at + 2_205]);
        assert!(
            (level - before).abs() < 0.1 * before,
            "RMS {level} at frame {at} of the overlap vs {before} before it"
        );
    }
    let peak = got.iter().fold(0.0f32, |peak, s| peak.max(s.abs()));
    assert!(peak <= 1.0, "peak {peak} clips");

    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_zero_crossfade_still_concatenates_the_two_tracks_sample_exactly() {
    let dir =
        std::env::temp_dir().join(format!("audio-engine-crossfade-off-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path_a = dir.join("a.wav");
    let path_b = dir.join("b.wav");
    write_sine_wav(&path_a, 0.5, 44_100, 440.0);
    write_sine_wav(&path_b, 0.5, 44_100, 660.0);
    let (reference_a, _, _) = decode_fully(path_a.to_str().unwrap());
    let (reference_b, _, _) = decode_fully(path_b.to_str().unwrap());

    let got = play_pair(CapturingSink::default(), &path_a, &path_b, Duration::ZERO);

    assert_eq!(
        got.len(),
        reference_a.len() + reference_b.len(),
        "crossfade off must stay gapless: no frames inserted, dropped or overlapped"
    );
    for (a, b) in got[reference_a.len()..].iter().zip(reference_b.iter()) {
        assert!((a - b).abs() < 1e-5, "{a} vs {b} within track b");
    }

    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_rate_change_at_the_boundary_falls_back_to_the_gapless_switch() {
    let sink = CapturingSink::default();
    let shared = sink.shared();
    let (engine, events) = Engine::new(move |_| Box::new(sink.clone()));

    let path_a = fixture_path("tone_mono_44100.wav");
    let path_b = fixture_path("sine1k_96000.wav");
    let (reference_b, _, _) = decode_fully(&path_b);

    send(&engine, Command::SetCrossfade(Duration::from_secs(1)));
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

    // The sink has to reopen at 96 kHz, which an overlap cannot survive: the boundary
    // stays the ordinary gapless one, and track b arrives whole rather than faded.
    assert!(wait_for(&events, Duration::from_secs(5), |e| matches!(
        e,
        EngineEvent::FormatChanged {
            sample_rate: 96_000,
            ..
        }
    )));
    assert!(wait_for(&events, Duration::from_secs(5), |e| *e
        == EngineEvent::TrackEnded));

    let got = shared.lock().unwrap().clone();
    assert_eq!(got.len(), reference_b.len());
    for (a, b) in got.iter().zip(reference_b.iter()) {
        assert!((a - b).abs() < 1e-5, "{a} vs {b} within track b");
    }
}

#[test]
fn with_nothing_queued_a_track_ends_on_its_own_rather_than_fading_into_silence() {
    let dir = std::env::temp_dir().join(format!(
        "audio-engine-crossfade-alone-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("a.wav");
    write_level_wav(&path, 0.5, 44_100, 0.4);
    let (reference, _, _) = decode_fully(path.to_str().unwrap());

    let sink = CapturingSink::default();
    let shared = sink.shared();
    let (engine, events) = Engine::new(move |_| Box::new(sink.clone()));
    send(&engine, Command::SetCrossfade(Duration::from_secs(12)));
    send(
        &engine,
        Command::Load {
            source: Box::new(FileSource::open(&path).unwrap()),
            hint: TrackMeta::default(),
            gain: TrackGain::default(),
        },
    );
    send(&engine, Command::Play);
    assert!(wait_for(&events, Duration::from_secs(5), |e| *e
        == EngineEvent::TrackEnded));

    let got = shared.lock().unwrap().clone();
    assert_eq!(got.len(), reference.len());
    // Past the engine's own fade-in from silence, the level is untouched: a 12 s
    // crossfade on a 0.5 s track with nothing queued does nothing at all.
    assert!((got[got.len() - 100] - 0.4).abs() < 1e-3);

    std::fs::remove_dir_all(&dir).unwrap();
}
