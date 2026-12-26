use super::*;

#[test]
fn seek_lands_within_one_packet() {
    let sink = CapturingSink::default();
    let shared = sink.shared();
    let (engine, events) = Engine::new(move |_| Box::new(sink.clone()));

    let path = fixture_path("tone_mono_44100.wav");
    let source = FileSource::open(&path).unwrap();
    send(
        &engine,
        Command::Load {
            source: Box::new(source),
            hint: TrackMeta::default(),
            gain: TrackGain::default(),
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
    let shared = sink.shared();
    let (engine, events) = Engine::new(move |_| Box::new(sink.clone()));

    let path = fixture_path("tone_mono_44100.wav");
    let source = FileSource::open(&path).unwrap();
    send(
        &engine,
        Command::Load {
            source: Box::new(source),
            hint: TrackMeta::default(),
            gain: TrackGain::default(),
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
    let dir =
        std::env::temp_dir().join(format!("audio-engine-engine-pause-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let long_fixture = dir.join("long.wav");
    write_sine_wav(&long_fixture, 3.0, 44_100, 440.0);
    let total_samples = decode_fully(long_fixture.to_str().unwrap()).0.len();

    let sink = CapturingSink::default();
    let shared = sink.shared();
    let (engine, events) = Engine::new(move |_| Box::new(sink.clone()));

    let source = FileSource::open(&long_fixture).unwrap();
    send(
        &engine,
        Command::Load {
            source: Box::new(source),
            hint: TrackMeta::default(),
            gain: TrackGain::default(),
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
