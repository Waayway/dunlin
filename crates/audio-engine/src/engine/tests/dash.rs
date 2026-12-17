use super::*;
use crate::source::DashSource;
use crate::source::dash::tests::{DashServer, TOTAL_FRAMES, quick_retry_config};

/// One FLAC block at 44.1 kHz: the brief's "within one packet of the target".
const ONE_PACKET: i64 = 4_096;
const RATE: f64 = 44_100.0;

/// Engine + events + server, with a capturing sink whose samples a test reads
/// after `TrackEnded`.
fn start() -> (Engine, EngineEvents, DashServer, Arc<Mutex<Vec<f32>>>) {
    let sink = CapturingSink::default();
    let shared = sink.shared();
    let (engine, events) = Engine::new(move |_| Box::new(sink.clone()));
    (engine, events, DashServer::start(), shared)
}

fn load(engine: &Engine, events: &EngineEvents, server: &DashServer) {
    send(
        engine,
        Command::Load {
            source: Box::new(DashSource::open(server.stream()).expect("open dash source")),
            hint: TrackMeta::default(),
            gain: TrackGain::default(),
        },
    );
    assert!(
        wait_for(events, Duration::from_secs(5), |e| matches!(
            e,
            EngineEvent::FormatChanged {
                sample_rate: 44_100,
                ..
            }
        )),
        "the dash stream should have opened at its own rate"
    );
}

fn play_to_the_end(engine: &Engine, events: &EngineEvents) {
    send(engine, Command::Play);
    assert!(
        wait_for(events, Duration::from_secs(20), |e| *e
            == EngineEvent::TrackEnded),
        "playback should reach the end of the dash stream"
    );
}

fn frames(shared: &Arc<Mutex<Vec<f32>>>) -> i64 {
    let samples = shared.lock().unwrap_or_else(|e| e.into_inner()).len();
    (samples / 2) as i64
}

fn assert_close(got: i64, want: i64, what: &str) {
    assert!(
        (got - want).abs() <= ONE_PACKET,
        "{what}: {got} frames, expected {want} +/- {ONE_PACKET}"
    );
}

#[test]
fn a_dash_stream_plays_through_to_the_end() {
    let (engine, events, server, shared) = start();
    load(&engine, &events, &server);
    play_to_the_end(&engine, &events);
    assert_eq!(frames(&shared), TOTAL_FRAMES as i64);
}

#[test]
fn seeking_to_the_middle_of_a_dash_stream_lands_on_the_target() {
    let (engine, events, server, shared) = start();
    load(&engine, &events, &server);

    send(&engine, Command::Seek(Duration::from_secs(1)));
    play_to_the_end(&engine, &events);

    // 1s into a 2s stream: a second's worth of audio should be left, even
    // though the restart began at the 0.511s segment boundary before it.
    assert_close(frames(&shared), RATE as i64, "seek to 1s");
}

#[test]
fn seeking_backwards_on_a_dash_stream_plays_from_the_earlier_point() {
    let (engine, events, server, shared) = start();
    load(&engine, &events, &server);

    send(&engine, Command::Seek(Duration::from_millis(1_500)));
    send(&engine, Command::Seek(Duration::from_millis(250)));
    play_to_the_end(&engine, &events);

    assert_close(frames(&shared), (RATE * 1.75) as i64, "seek back to 0.25s");
}

#[test]
fn seeking_into_the_last_segment_plays_only_its_tail() {
    let (engine, events, server, shared) = start();
    load(&engine, &events, &server);

    send(&engine, Command::Seek(Duration::from_millis(1_800)));
    play_to_the_end(&engine, &events);

    assert_close(frames(&shared), (RATE * 0.2) as i64, "seek to 1.8s");
}

#[test]
fn a_missing_segment_errors_and_leaves_the_engine_usable() {
    let sink = CapturingSink::default();
    let shared = sink.shared();
    let (engine, events) = Engine::new(move |_| Box::new(sink.clone()));
    let server = DashServer::start_without(&["/seg-3.m4s"]);

    send(
        &engine,
        Command::Load {
            source: Box::new(
                DashSource::with_config(server.stream(), quick_retry_config())
                    .expect("open dash source"),
            ),
            hint: TrackMeta::default(),
            gain: TrackGain::default(),
        },
    );
    send(&engine, Command::Play);
    assert!(
        wait_for(&events, Duration::from_secs(20), |e| matches!(
            e,
            EngineEvent::Error(_)
        )),
        "the 404 on segment 3 should surface as an engine error"
    );

    // Still usable: a different track loads and plays to completion.
    let path = fixture_path("tone_mono_44100.wav");
    send(
        &engine,
        Command::Load {
            source: Box::new(FileSource::open(&path).expect("fixture")),
            hint: TrackMeta::default(),
            gain: TrackGain::default(),
        },
    );
    send(&engine, Command::Play);
    assert!(
        wait_for(&events, Duration::from_secs(20), |e| *e
            == EngineEvent::TrackEnded),
        "the engine should still play a fresh track after a failed dash stream"
    );
    assert!(frames(&shared) > 0);
}

#[test]
fn a_stream_with_neither_byte_nor_time_seeking_still_reports_an_error() {
    let sink = CapturingSink::default();
    let (engine, events) = Engine::new(move |_| Box::new(sink.clone()));
    let server = DashServer::start();
    let mut stream = server.stream();
    stream.segment_durations.clear(); // no timeline: no time seeking offered

    send(
        &engine,
        Command::Load {
            source: Box::new(DashSource::open(stream).expect("open dash source")),
            hint: TrackMeta::default(),
            gain: TrackGain::default(),
        },
    );
    assert!(wait_for(&events, Duration::from_secs(5), |e| matches!(
        e,
        EngineEvent::FormatChanged { .. }
    )));

    send(&engine, Command::Seek(Duration::from_secs(1)));
    assert!(
        wait_for(&events, Duration::from_secs(5), |e| matches!(
            e,
            EngineEvent::Error(message) if message.contains("seek failed")
        )),
        "an unseekable stream keeps the old behaviour: an error event"
    );
}
