//! The two queues: the user queue that plays next and the rest of the context behind it,
//! plus the entry ids a shell removes rows by.

mod support;

use dunlin_core::dto::{PlaySource, ShuffleMode};
use dunlin_core::{Core, FacadeError};
use support::{ALBUM, FIRST_TRACK, SEED, run};

/// A core with the fixture album loaded and playing.
fn playing_album() -> Core {
    let core = Core::fake(SEED);
    run(core.play(PlaySource::Album {
        id: ALBUM.to_string(),
        start_at: None,
    }))
    .expect("the fixture album plays");
    core
}

/// Two favorite track ids, which the facade has already handed out and so can resolve.
fn two_favorites(core: &Core) -> Vec<String> {
    run(core.library())
        .expect("the fake library")
        .favorite_tracks
        .iter()
        .take(2)
        .map(|track| track.id.clone())
        .collect()
}

#[test]
fn enqueued_tracks_land_in_the_user_queue_with_their_own_entry_ids() {
    let core = playing_album();
    let ids = two_favorites(&core);
    run(core.enqueue(ids.clone())).expect("enqueued");

    let snapshot = core.player_state();
    assert_eq!(snapshot.user_queue.len(), 2);
    assert_eq!(
        snapshot
            .user_queue
            .iter()
            .map(|item| item.entry_id.as_str())
            .collect::<Vec<_>>(),
        vec!["u:0", "u:1"],
        "a user-queue entry id names its slot"
    );
    assert_eq!(
        snapshot
            .user_queue
            .iter()
            .map(|item| item.track.id.clone())
            .collect::<Vec<_>>(),
        ids
    );
    assert_eq!(
        snapshot.context_queue.len(),
        4,
        "the context queue is untouched"
    );
}

#[test]
fn the_user_queue_plays_before_the_rest_of_the_context() {
    let core = playing_album();
    let ids = two_favorites(&core);
    run(core.enqueue(ids.clone())).expect("enqueued");

    run(core.next()).expect("skips");
    let snapshot = core.player_state();
    assert_eq!(
        snapshot.current.map(|track| track.id),
        Some(ids[0].clone()),
        "a queued track plays before the album continues"
    );
    assert_eq!(
        snapshot.user_queue.len(),
        1,
        "and is gone once it has played"
    );
    assert_eq!(
        snapshot.context_queue.len(),
        4,
        "the album has not advanced yet"
    );
}

#[test]
fn a_context_entry_id_names_its_place_in_the_whole_queue() {
    let core = playing_album();
    let entry_ids: Vec<String> = core
        .player_state()
        .context_queue
        .iter()
        .map(|item| item.entry_id.clone())
        .collect();
    assert_eq!(
        entry_ids,
        vec!["c:1", "c:2", "c:3", "c:4"],
        "the tail the snapshot shows is still numbered from the queue's own start"
    );
}

#[test]
fn removing_a_queue_entry_works_for_both_queues_and_refuses_anything_else() {
    let core = playing_album();
    run(core.enqueue(two_favorites(&core))).expect("enqueued");

    run(core.remove_from_queue("u:0".to_string())).expect("drops a user-queue entry");
    assert_eq!(core.player_state().user_queue.len(), 1);

    let entry = core.player_state().context_queue[0].entry_id.clone();
    run(core.remove_from_queue(entry)).expect("drops a context entry");
    assert_eq!(core.player_state().context_queue.len(), 3);

    assert!(matches!(
        run(core.remove_from_queue("not-an-entry".to_string())),
        Err(FacadeError::NoQueueEntry { .. })
    ));
}

#[test]
fn jumping_to_a_queue_entry_keeps_the_rest_of_both_queues() {
    let core = playing_album();
    run(core.enqueue(two_favorites(&core))).expect("enqueued");

    let target = core.player_state().context_queue[2].clone();
    run(core.jump_to(target.entry_id.clone())).expect("jumps to a context entry");
    let snapshot = core.player_state();
    assert_eq!(
        snapshot.current.map(|track| track.id),
        Some(target.track.id),
        "the jumped-to track is now playing"
    );
    assert_eq!(
        snapshot.context_queue.len(),
        1,
        "only what came after the jumped-to track is left in the context queue"
    );
    assert_eq!(
        snapshot.user_queue.len(),
        2,
        "the user queue is untouched by a context jump"
    );

    assert!(matches!(
        run(core.jump_to("not-an-entry".to_string())),
        Err(FacadeError::NoQueueEntry { .. })
    ));
}

#[test]
fn jumping_to_a_user_queue_entry_keeps_the_context_queue() {
    let core = playing_album();
    run(core.enqueue(two_favorites(&core))).expect("enqueued");

    let target = core.player_state().user_queue[1].entry_id.clone();
    run(core.jump_to(target)).expect("jumps to a user-queue entry");
    let snapshot = core.player_state();
    assert_eq!(
        snapshot.user_queue.len(),
        0,
        "jumping past the first user-queue entry drops it too, same as a normal skip"
    );
    assert_eq!(
        snapshot.context_queue.len(),
        4,
        "the context queue is untouched by a user-queue jump"
    );
}

#[test]
fn clearing_the_user_queue_leaves_the_context_queue_alone() {
    let core = playing_album();
    run(core.enqueue(two_favorites(&core))).expect("enqueued");

    run(core.clear_user_queue()).expect("clears the user queue");
    let snapshot = core.player_state();
    assert_eq!(snapshot.user_queue.len(), 0);
    assert_eq!(
        snapshot.context_queue.len(),
        4,
        "the context queue is untouched by clearing the user queue"
    );
}

#[test]
fn every_shuffle_mode_is_reachable_and_off_restores_the_order() {
    let core = playing_album();
    let original: Vec<String> = core
        .player_state()
        .context_queue
        .iter()
        .map(|item| item.track.id.clone())
        .collect();

    for mode in [
        ShuffleMode::Tracks,
        ShuffleMode::AlbumRuns,
        ShuffleMode::ArtistRuns,
    ] {
        run(core.set_shuffle(mode)).expect("shuffles");
        let snapshot = core.player_state();
        assert_eq!(snapshot.shuffle, mode);
        assert_eq!(
            snapshot.context_queue.len(),
            original.len(),
            "shuffling never loses or invents a track"
        );
        assert_eq!(
            snapshot.current.map(|track| track.id),
            Some(FIRST_TRACK.to_string()),
            "the track that is playing stays playing"
        );
    }

    run(core.set_shuffle(ShuffleMode::Off)).expect("unshuffles");
    let restored = core.player_state();
    assert_eq!(restored.shuffle, ShuffleMode::Off);
    assert_eq!(
        restored
            .context_queue
            .iter()
            .map(|item| item.track.id.clone())
            .collect::<Vec<_>>(),
        original,
        "turning shuffle off puts the album back in album order"
    );
}

#[test]
fn a_queued_track_that_may_not_be_played_is_refused_rather_than_dropped_silently() {
    let core = Core::fake(SEED);
    let ai_track = run(core.search("Tape Hiss".to_string()))
        .expect("search")
        .tracks
        .into_iter()
        .find(|track| track.ai)
        .expect("the fixture AI track");
    assert!(matches!(
        run(core.enqueue(vec![ai_track.id])),
        Err(FacadeError::NothingPlayable { .. })
    ));
}
