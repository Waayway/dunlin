//! The transport, the two queues, the shuffle modes and the volume curve — the whole
//! player, driven with no audio device and no UI.

mod support;

use std::time::Instant;

use dunlin_core::dto::{PlaySource, PlaybackStatus, RepeatMode};
use dunlin_core::{Core, FacadeError};
use support::{AI_ALBUM, ALBUM, ALBUM_TITLE, FIRST_TRACK, SEED, run};

/// A core with the fixture album loaded and playing, which is where most of these start.
fn playing_album() -> Core {
    let core = Core::fake(SEED);
    run(core.play(PlaySource::Album {
        id: ALBUM.to_string(),
        start_at: None,
    }))
    .expect("the fixture album plays");
    core
}

#[test]
fn playing_an_album_starts_at_the_first_track_and_queues_the_rest() {
    let core = playing_album();
    let snapshot = core.player_state();

    assert_eq!(snapshot.status, PlaybackStatus::Playing);
    assert_eq!(
        snapshot.current.as_ref().map(|track| track.id.as_str()),
        Some(FIRST_TRACK)
    );
    assert_eq!(snapshot.context_label, ALBUM_TITLE);
    assert_eq!(snapshot.context_queue.len(), 4, "the other four tracks");
    assert!(snapshot.user_queue.is_empty());
    assert_eq!(snapshot.duration_ms, 198_000);
    assert_eq!(snapshot.error, None);
}

#[test]
fn playing_an_album_from_a_chosen_track_starts_there() {
    let core = Core::fake(SEED);
    let tracks = run(core.album(ALBUM.to_string()))
        .expect("a fixture album")
        .tracks;
    let third = tracks[2].id.clone();

    run(core.play(PlaySource::Album {
        id: ALBUM.to_string(),
        start_at: Some(third.clone()),
    }))
    .expect("plays");

    let snapshot = core.player_state();
    assert_eq!(
        snapshot.current.map(|track| track.id),
        Some(third),
        "the track the user pressed is the one that plays"
    );
    assert_eq!(snapshot.context_queue.len(), 2);
}

#[test]
fn pause_and_resume_move_the_status_and_nothing_else() {
    let core = playing_album();
    run(core.pause()).expect("pauses");
    assert_eq!(core.player_state().status, PlaybackStatus::Paused);
    run(core.resume()).expect("resumes");
    assert_eq!(core.player_state().status, PlaybackStatus::Playing);
}

#[test]
fn next_and_previous_walk_the_queue() {
    let core = playing_album();
    run(core.next()).expect("skips");
    let after_next = core.player_state();
    assert_eq!(after_next.context_queue.len(), 3);
    assert_ne!(
        after_next.current.as_ref().map(|track| track.id.as_str()),
        Some(FIRST_TRACK)
    );
    run(core.previous()).expect("goes back");
    assert_eq!(
        core.player_state().current.map(|track| track.id),
        Some(FIRST_TRACK.to_string())
    );
}

#[test]
fn seeking_takes_milliseconds_and_clamps_to_the_track() {
    let core = playing_album();
    run(core.seek(42_000)).expect("seeks");
    assert_eq!(core.player_state().position_ms, 42_000);
    run(core.seek(9_000_000)).expect("seeks past the end");
    assert_eq!(
        core.player_state().position_ms,
        198_000,
        "clamped to the track's own length"
    );
}

#[test]
fn repeat_modes_round_trip_through_the_snapshot() {
    let core = playing_album();
    for mode in [RepeatMode::All, RepeatMode::One, RepeatMode::Off] {
        run(core.set_repeat(mode)).expect("sets repeat");
        assert_eq!(core.player_state().repeat, mode);
    }
}

/// F-24: not persisted, so every fresh core starts at normal speed, and a change is
/// visible on the very next snapshot.
#[test]
fn speed_changes_are_visible_on_the_snapshot_and_clamped_not_refused() {
    let core = playing_album();
    assert_eq!(
        core.player_state().speed,
        app_core::PlaybackSpeed::NORMAL.as_f32(),
        "normal out of the box"
    );

    run(core.set_speed(1.25)).expect("applied");
    assert_eq!(core.player_state().speed, 1.25);

    run(core.set_speed(99.0)).expect("clamped rather than refused");
    assert_eq!(
        core.player_state().speed,
        app_core::PlaybackSpeed::MAX.as_f32()
    );
}

/// The volume boundary: the facade takes a slider *position*, the player holds the linear
/// gain, and the snapshot reads the position back. Equal slider distance is equal dB, so
/// the two halves of the slider must not be equal in gain.
#[test]
fn a_volume_position_becomes_a_gain_and_reads_back_as_the_same_position() {
    let core = playing_album();
    for position in [0.0_f32, 0.25, 0.7, 1.0] {
        run(core.set_volume_position(position)).expect("sets the volume");
        let read_back = core.player_state().volume_position;
        assert!(
            (read_back - position).abs() < 1e-3,
            "{position} came back as {read_back}"
        );
    }

    run(core.set_volume_position(0.5)).expect("sets the volume");
    let half = app_core::volume::position_to_gain(0.5);
    assert!(
        half < 0.1,
        "halfway up a dB slider is {half}, not half the amplitude"
    );
    assert_eq!(
        app_core::volume::position_to_gain(0.0),
        0.0,
        "mute is silence"
    );
    assert_eq!(
        app_core::volume::position_to_gain(1.0),
        1.0,
        "the top is unity"
    );
}

#[test]
fn an_id_the_facade_never_handed_out_cannot_be_played() {
    let core = Core::fake(SEED);
    assert!(matches!(
        run(core.play(PlaySource::SingleTrack {
            id: "track-nobody-has-seen".to_string()
        })),
        Err(FacadeError::TrackNotLoaded { .. })
    ));
    assert!(matches!(
        run(core.enqueue(vec!["track-nobody-has-seen".to_string()])),
        Err(FacadeError::TrackNotLoaded { .. })
    ));
}

/// The AI filter applied to a whole list rather than to one press: every track on the
/// AI-labelled album is filtered out, so there is nothing left to play and the facade
/// says so instead of loading an empty queue.
#[test]
fn an_album_with_nothing_playable_on_it_is_refused() {
    let core = Core::fake(SEED);
    let detail = run(core.album(AI_ALBUM.to_string())).expect("the page still loads");
    assert!(
        detail.tracks.is_empty(),
        "a playable list holds no AI track while they are off"
    );
    assert!(matches!(
        run(core.play(PlaySource::Album {
            id: AI_ALBUM.to_string(),
            start_at: None
        })),
        Err(FacadeError::NothingPlayable { .. })
    ));
}

#[test]
fn an_explicit_track_list_plays_in_the_order_it_was_given() {
    let core = Core::fake(SEED);
    let tracks = run(core.album(ALBUM.to_string()))
        .expect("a fixture album")
        .tracks;
    let ids: Vec<String> = tracks.iter().rev().map(|track| track.id.clone()).collect();

    run(core.play(PlaySource::Tracks {
        ids: ids.clone(),
        label: "Search results".to_string(),
        start_at: None,
    }))
    .expect("plays");

    let snapshot = core.player_state();
    assert_eq!(snapshot.context_label, "Search results");
    assert_eq!(snapshot.current.map(|track| track.id), Some(ids[0].clone()));
}

/// D-21: "Play next" from the track menu has to land ahead of whatever "Add to queue"
/// already put in the user queue, not behind it.
#[test]
fn enqueue_next_jumps_ahead_of_whatever_add_to_queue_already_queued() {
    let core = playing_album();
    let tracks = run(core.album(ALBUM.to_string()))
        .expect("a fixture album")
        .tracks;

    run(core.enqueue(vec![tracks[4].id.clone()])).expect("add to queue");
    run(core.enqueue_next(vec![tracks[2].id.clone()])).expect("play next");

    let snapshot = core.player_state();
    assert_eq!(
        snapshot.user_queue[0].track.id, tracks[2].id,
        "play next lands ahead of what add to queue already holds"
    );
    assert_eq!(snapshot.user_queue[1].track.id, tracks[4].id);
}

#[test]
fn enqueue_next_refuses_an_id_the_facade_never_handed_out() {
    let core = playing_album();
    assert!(matches!(
        run(core.enqueue_next(vec!["track-nobody-has-seen".to_string()])),
        Err(FacadeError::TrackNotLoaded { .. })
    ));
}

#[test]
fn pumping_an_idle_core_reports_nothing_and_changes_nothing() {
    let core = Core::fake(SEED);
    let outcome = core.pump(Instant::now());
    assert!(!outcome.listen_recorded);
    assert!(!outcome.sleep_expired);
    assert_eq!(outcome.snapshot.status, PlaybackStatus::Idle);
    assert_eq!(outcome.snapshot.current, None);
}
