use super::*;
use crate::sink::NullSink;
use crate::source::MemorySource;

#[test]
fn play_to_end_emits_track_ended_and_matches_fixture_pcm() {
    let dir = std::env::temp_dir().join(format!(
        "audio-engine-engine-play-to-end-{}",
        std::process::id()
    ));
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
            gain: TrackGain::default(),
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
            gain: TrackGain::default(),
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
            gain: TrackGain::default(),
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
fn dropping_the_engine_joins_its_thread_without_hanging() {
    let (engine, _events) = Engine::new(|_| Box::new(NullSink::new()));
    let source = MemorySource::new(std::fs::read(fixture_path("tone_mono_44100.wav")).unwrap());
    send(
        &engine,
        Command::Load {
            source: Box::new(source),
            hint: TrackMeta::default(),
            gain: TrackGain::default(),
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
