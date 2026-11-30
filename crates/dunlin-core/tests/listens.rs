//! What a finished listen costs the app: a row in the local play history and one call to
//! the play reporter the scrobblers sit behind.

mod support;

use std::sync::Arc;
use std::time::Instant;

use dunlin_core::Core;
use dunlin_core::dto::PlaySource;
use support::{ALBUM, FIRST_TRACK, RecordingReporter, SEED, run};

/// Walks the position forward in steps `app_core::ListenWatch` credits as playback
/// (anything over four seconds would be read as a seek and credited to nothing).
/// Ten four-second steps is 40 s, comfortably past the 30 s threshold.
fn listen_through(core: &Core) {
    for step in 1..=10 {
        run(core.seek(step * 4_000)).expect("seeks");
    }
}

#[test]
fn a_finished_listen_is_written_to_the_history_and_reported_once() {
    let reporter = Arc::new(RecordingReporter::default());
    let core = Core::fake_with_reporter(SEED, reporter.clone());

    let before = run(core.history()).expect("the history loads").len();
    run(core.play(PlaySource::Album {
        id: ALBUM.to_string(),
        start_at: None,
    }))
    .expect("plays");
    listen_through(&core);

    let outcome = core.pump(Instant::now());
    assert!(
        outcome.listen_recorded,
        "40 s of a 198 s track is past the threshold"
    );
    assert!(
        outcome.states_seen > 0,
        "the pump read the player's snapshots"
    );

    // The scrobble hook fired, exactly once, for the track that played.
    let listens = reporter.listens();
    assert_eq!(
        listens.len(),
        1,
        "a listen is reported once, not per snapshot"
    );
    assert_eq!(listens[0].track.as_str(), FIRST_TRACK);

    // And the history grew by that one row, newest first.
    let after = run(core.history()).expect("the history loads");
    assert_eq!(after.len(), before + 1);
    let recorded = after
        .iter()
        .find(|entry| entry.track.id == FIRST_TRACK)
        .expect("the track that played is in the history");
    assert!(recorded.listened_secs > 0);
    assert!(recorded.id > 0, "a row id, so a single row can be deleted");
}

#[test]
fn a_track_that_barely_played_is_neither_recorded_nor_reported() {
    let reporter = Arc::new(RecordingReporter::default());
    let core = Core::fake_with_reporter(SEED, reporter.clone());

    let before = run(core.history()).expect("the history loads").len();
    run(core.play(PlaySource::Album {
        id: ALBUM.to_string(),
        start_at: None,
    }))
    .expect("plays");
    run(core.seek(4_000)).expect("four seconds in");

    assert!(!core.pump(Instant::now()).listen_recorded);
    assert!(reporter.listens().is_empty());
    assert_eq!(
        run(core.history()).expect("the history loads").len(),
        before
    );
}

#[test]
fn the_history_page_reads_the_sample_plays_the_seed_laid_out() {
    let core = Core::fake(SEED);
    let history = run(core.history()).expect("the history loads");
    assert!(
        !history.is_empty(),
        "Core::fake seeds a few weeks of plays, so the history page has something to show"
    );
    assert!(history.iter().all(|entry| entry.played_at_unix > 0));
    assert!(history.iter().all(|entry| !entry.track.title.is_empty()));
}
