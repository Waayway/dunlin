use super::*;

#[test]
fn gapless_queue_concatenates_with_no_inserted_frames_for_equal_rates() {
    let dir = std::env::temp_dir().join(format!(
        "audio-engine-engine-gapless-equal-rate-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path_a = dir.join("a.wav");
    let path_b = dir.join("b.wav");
    write_sine_wav(&path_a, 0.5, 44_100, 440.0);
    write_sine_wav(&path_b, 0.5, 44_100, 660.0);
    let (reference_a, _, _) = decode_fully(path_a.to_str().unwrap());
    let (reference_b, _, _) = decode_fully(path_b.to_str().unwrap());

    let sink = CapturingSink::default();
    let shared = sink.shared();
    let (engine, events) = Engine::new(move |_| Box::new(sink.clone()));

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
            hint: TrackMeta {
                title: Some("b".to_string()),
                duration_hint: None,
            },
            gain: TrackGain::default(),
        },
    );
    send(&engine, Command::Play);
    assert!(wait_for(&events, Duration::from_secs(5), |e| matches!(
        e,
        EngineEvent::TrackStarted { .. }
    )));
    assert!(wait_for(&events, Duration::from_secs(5), |e| *e
        == EngineEvent::TrackEnded));

    let got = shared.lock().unwrap().clone();
    assert_eq!(
        got.len(),
        reference_a.len() + reference_b.len(),
        "no frames inserted or dropped at the boundary"
    );

    let skip = 500; // past the engine's fade-in from silence on Play.
    for (a, b) in got[skip..reference_a.len()]
        .iter()
        .zip(reference_a[skip..].iter())
    {
        assert!((a - b).abs() < 1e-5, "{a} vs {b} within track a");
    }
    for (a, b) in got[reference_a.len()..].iter().zip(reference_b.iter()) {
        assert!(
            (a - b).abs() < 1e-5,
            "{a} vs {b} within track b (boundary should be sample-exact)"
        );
    }

    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn gapless_queue_reopens_the_sink_on_a_rate_change() {
    let sink = CapturingSink::default();
    let shared = sink.shared();
    let (engine, events) = Engine::new(move |_| Box::new(sink.clone()));

    let path_a = fixture_path("tone_mono_44100.wav");
    let path_b = fixture_path("sine1k_96000.wav"); // same channel count, different rate.
    let (reference_b, _, _) = decode_fully(&path_b);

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

    // The boundary reopens the sink at the new rate: a second FormatChanged.
    assert!(wait_for(&events, Duration::from_secs(5), |e| matches!(
        e,
        EngineEvent::FormatChanged {
            sample_rate: 96_000,
            ..
        }
    )));
    assert!(wait_for(&events, Duration::from_secs(5), |e| *e
        == EngineEvent::TrackEnded));

    // `CapturingSink::open` clears its buffer (same "fresh recording" shape
    // as `WavSink`), so only track b's samples remain post-reopen; whether
    // frames already handed to a real device survive a reopen is sink
    // hardware-dependent and not provable without real hardware (the
    // "smallest possible gap" the brief asks to document, not eliminate).
    let got = shared.lock().unwrap().clone();
    assert_eq!(got.len(), reference_b.len());
    for (a, b) in got.iter().zip(reference_b.iter()) {
        assert!(
            (a - b).abs() < 1e-5,
            "{a} vs {b} within track b after the reopen"
        );
    }
}
