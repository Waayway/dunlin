use app_core::{AlbumId, ArtistId, Quality, TrackDuration, TrackId};

use super::*;

fn track(id: &str) -> Track {
    Track {
        id: TrackId::new(id),
        title: id.to_string(),
        artist_id: ArtistId::new("a1"),
        artist_name: "Artist".to_string(),
        album_id: AlbumId::new("al1"),
        album_title: "Album".to_string(),
        track_number: 1,
        duration: TrackDuration::from_secs(200),
        quality: Quality::Lossless,
        explicit: false,
        cover: None,
    }
}

fn tracks() -> Vec<Track> {
    vec![track("t1"), track("t2"), track("t3")]
}

fn many(count: usize) -> Vec<Track> {
    (0..count).map(|i| track(&format!("t{i}"))).collect()
}

fn ids(queue: &Queue) -> Vec<String> {
    queue
        .tracks()
        .iter()
        .map(|t| t.id.as_str().to_string())
        .collect()
}

fn current_id(queue: &Queue) -> Option<String> {
    queue.current().map(|t| t.id.as_str().to_string())
}

fn next_id(queue: &Queue) -> Option<String> {
    queue.peek_next().map(|t| t.id.as_str().to_string())
}

#[test]
fn starts_at_the_requested_index() {
    let q = Queue::new(tracks(), 1);
    assert_eq!(q.index(), Some(1));
    assert_eq!(current_id(&q).as_deref(), Some("t2"));
}

#[test]
fn start_index_out_of_range_clamps_to_the_last_track() {
    let q = Queue::new(tracks(), 50);
    assert_eq!(q.index(), Some(2));
}

#[test]
fn an_empty_queue_has_no_current_track() {
    let q = Queue::new(Vec::new(), 0);
    assert_eq!(q.index(), None);
    assert!(q.current().is_none());
    assert!(q.peek_next().is_none());
}

#[test]
fn peek_next_does_not_move_the_index() {
    let q = Queue::new(tracks(), 0);
    assert_eq!(next_id(&q).as_deref(), Some("t2"));
    assert_eq!(q.index(), Some(0));
}

#[test]
fn advance_moves_forward_through_the_queue() {
    let mut q = Queue::new(tracks(), 0);
    assert_eq!(q.advance().unwrap().id, TrackId::new("t2"));
    assert_eq!(q.advance().unwrap().id, TrackId::new("t3"));
}

#[test]
fn advance_at_the_last_track_is_a_no_op_without_repeat() {
    let mut q = Queue::new(tracks(), 2);
    assert!(q.advance().is_none());
    assert_eq!(q.index(), Some(2), "index must stay put, not wrap to 0");
}

#[test]
fn move_to_previous_moves_backward_through_the_queue() {
    let mut q = Queue::new(tracks(), 2);
    assert_eq!(q.move_to_previous().unwrap().id, TrackId::new("t2"));
    assert_eq!(q.move_to_previous().unwrap().id, TrackId::new("t1"));
}

#[test]
fn move_to_previous_at_the_first_track_is_a_no_op_without_repeat() {
    let mut q = Queue::new(tracks(), 0);
    assert!(q.move_to_previous().is_none());
    assert_eq!(
        q.index(),
        Some(0),
        "index must stay put, not wrap to the end"
    );
}

#[test]
fn advance_and_move_to_previous_on_an_empty_queue_stay_none() {
    let mut q = Queue::new(Vec::new(), 0);
    assert!(q.advance().is_none());
    assert!(q.move_to_previous().is_none());
    assert_eq!(q.index(), None);
}

// --- repeat modes ---

#[test]
fn repeat_all_wraps_past_the_end_of_the_queue() {
    let mut q = Queue::new(tracks(), 2);
    q.set_repeat(RepeatMode::All);
    assert_eq!(next_id(&q).as_deref(), Some("t1"));
    assert_eq!(q.advance().unwrap().id, TrackId::new("t1"));
    assert_eq!(q.index(), Some(0));
}

#[test]
fn repeat_all_wraps_backwards_from_the_first_track() {
    let mut q = Queue::new(tracks(), 0);
    q.set_repeat(RepeatMode::All);
    assert_eq!(q.move_to_previous().unwrap().id, TrackId::new("t3"));
}

#[test]
fn repeat_one_replays_the_same_track_when_it_ends() {
    let mut q = Queue::new(tracks(), 1);
    q.set_repeat(RepeatMode::One);
    assert_eq!(
        next_id(&q).as_deref(),
        Some("t2"),
        "the gapless prefetch should pre-open the same track again"
    );
    assert_eq!(q.advance().unwrap().id, TrackId::new("t2"));
    assert_eq!(q.index(), Some(1));
}

#[test]
fn an_explicit_skip_ignores_repeat_one_and_moves_on() {
    let mut q = Queue::new(tracks(), 1);
    q.set_repeat(RepeatMode::One);
    assert_eq!(q.skip_next().unwrap().id, TrackId::new("t3"));
}

#[test]
fn an_explicit_skip_at_the_end_wraps_whenever_repeat_is_on() {
    for mode in [RepeatMode::All, RepeatMode::One] {
        let mut q = Queue::new(tracks(), 2);
        q.set_repeat(mode);
        assert_eq!(q.skip_next().unwrap().id, TrackId::new("t1"), "{mode:?}");
    }
    let mut off = Queue::new(tracks(), 2);
    assert!(off.skip_next().is_none());
    assert_eq!(off.index(), Some(2));
}

#[test]
fn repeat_one_on_a_single_track_queue_stays_on_it_both_ways() {
    let mut q = Queue::new(vec![track("only")], 0);
    q.set_repeat(RepeatMode::One);
    assert_eq!(q.advance().unwrap().id, TrackId::new("only"));
    assert_eq!(q.skip_next().unwrap().id, TrackId::new("only"));
    assert_eq!(q.move_to_previous().unwrap().id, TrackId::new("only"));
}

#[test]
fn repeat_never_resurrects_an_emptied_queue() {
    let mut q = Queue::new(tracks(), 0);
    q.set_repeat(RepeatMode::All);
    for _ in 0..3 {
        q.remove(0);
    }
    assert_eq!(q.index(), None);
    assert!(q.advance().is_none());
    assert!(q.peek_next().is_none());
}

// --- enqueue ---

#[test]
fn enqueue_next_inserts_right_after_the_current_track() {
    let mut q = Queue::new(tracks(), 0);
    assert!(!q.enqueue_next(vec![track("new")]));
    assert_eq!(ids(&q), ["t1", "new", "t2", "t3"]);
    assert_eq!(q.index(), Some(0), "the current track must not move");
}

#[test]
fn enqueue_next_changes_what_the_prefetch_should_have_pre_opened() {
    let mut q = Queue::new(tracks(), 0);
    let already_prefetched = next_id(&q);
    assert_eq!(already_prefetched.as_deref(), Some("t2"));

    q.enqueue_next(vec![track("jumped-the-line")]);
    assert_ne!(
        next_id(&q),
        already_prefetched,
        "an enqueue-next must invalidate a prefetch of the old next track"
    );
    assert_eq!(next_id(&q).as_deref(), Some("jumped-the-line"));
}

#[test]
fn enqueue_last_appends_and_only_disturbs_the_prefetch_at_the_end_of_the_queue() {
    let mut q = Queue::new(tracks(), 0);
    let before = next_id(&q);
    q.enqueue_last(vec![track("tail")]);
    assert_eq!(ids(&q), ["t1", "t2", "t3", "tail"]);
    assert_eq!(next_id(&q), before, "nothing about 'next' changed");

    let mut last = Queue::new(tracks(), 2);
    assert_eq!(next_id(&last), None);
    last.enqueue_last(vec![track("tail")]);
    assert_eq!(next_id(&last).as_deref(), Some("tail"));
}

#[test]
fn enqueueing_into_an_empty_queue_makes_the_first_track_current() {
    for mut q in [Queue::default(), Queue::default()] {
        assert!(q.enqueue_next(tracks()));
        assert_eq!(q.index(), Some(0));
        assert_eq!(current_id(&q).as_deref(), Some("t1"));
    }
    let mut q = Queue::default();
    assert!(q.enqueue_last(tracks()));
    assert_eq!(current_id(&q).as_deref(), Some("t1"));
}

#[test]
fn enqueueing_nothing_is_a_no_op() {
    let mut q = Queue::new(tracks(), 0);
    assert!(!q.enqueue_next(Vec::new()));
    assert!(!q.enqueue_last(Vec::new()));
    assert_eq!(ids(&q), ["t1", "t2", "t3"]);
}

// --- remove / move while playing ---

#[test]
fn removing_a_track_before_the_current_one_keeps_playback_on_it() {
    let mut q = Queue::new(tracks(), 2);
    assert!(!q.remove(0));
    assert_eq!(q.index(), Some(1));
    assert_eq!(current_id(&q).as_deref(), Some("t3"));
}

#[test]
fn removing_a_track_after_the_current_one_leaves_the_index_alone() {
    let mut q = Queue::new(tracks(), 0);
    assert!(!q.remove(2));
    assert_eq!(q.index(), Some(0));
    assert_eq!(ids(&q), ["t1", "t2"]);
}

#[test]
fn removing_the_current_track_moves_playback_onto_the_next_one() {
    let mut q = Queue::new(tracks(), 1);
    assert!(q.remove(1), "the caller has to load the new current track");
    assert_eq!(q.index(), Some(1));
    assert_eq!(current_id(&q).as_deref(), Some("t3"));
}

#[test]
fn removing_the_current_last_track_falls_back_onto_the_new_last_one() {
    let mut q = Queue::new(tracks(), 2);
    assert!(q.remove(2));
    assert_eq!(q.index(), Some(1));
    assert_eq!(current_id(&q).as_deref(), Some("t2"));
}

#[test]
fn removing_the_only_track_empties_the_queue() {
    let mut q = Queue::new(vec![track("only")], 0);
    assert!(q.remove(0));
    assert_eq!(q.index(), None);
    assert!(q.current().is_none());
}

#[test]
fn removing_out_of_range_is_a_no_op() {
    let mut q = Queue::new(tracks(), 1);
    assert!(!q.remove(9));
    assert_eq!(ids(&q), ["t1", "t2", "t3"]);
    assert_eq!(q.index(), Some(1));
}

#[test]
fn moving_the_current_track_follows_it() {
    let mut q = Queue::new(tracks(), 0);
    q.move_track(0, 2);
    assert_eq!(ids(&q), ["t2", "t3", "t1"]);
    assert_eq!(q.index(), Some(2));
    assert_eq!(current_id(&q).as_deref(), Some("t1"));
}

#[test]
fn moving_a_track_across_the_current_one_shifts_the_index() {
    let mut q = Queue::new(many(5), 2);
    assert_eq!(current_id(&q).as_deref(), Some("t2"));

    // From before the current track to after it: everything in between slides down.
    q.move_track(0, 4);
    assert_eq!(ids(&q), ["t1", "t2", "t3", "t4", "t0"]);
    assert_eq!(current_id(&q).as_deref(), Some("t2"));
    assert_eq!(q.index(), Some(1));

    // ...and the other way round: from after the current track to before it.
    q.move_track(4, 0);
    assert_eq!(ids(&q), ["t0", "t1", "t2", "t3", "t4"]);
    assert_eq!(current_id(&q).as_deref(), Some("t2"));
    assert_eq!(q.index(), Some(2));
}

#[test]
fn moving_entirely_on_one_side_of_the_current_track_leaves_the_index_alone() {
    let mut q = Queue::new(many(5), 2);
    q.move_track(3, 4);
    assert_eq!(q.index(), Some(2));
    assert_eq!(current_id(&q).as_deref(), Some("t2"));
}

#[test]
fn moving_up_next_changes_what_the_prefetch_should_pre_open() {
    let mut q = Queue::new(many(4), 0);
    assert_eq!(next_id(&q).as_deref(), Some("t1"));
    q.move_track(3, 1);
    assert_eq!(next_id(&q).as_deref(), Some("t3"));
}

#[test]
fn an_out_of_range_or_null_move_is_a_no_op() {
    let mut q = Queue::new(tracks(), 1);
    q.move_track(0, 9);
    q.move_track(9, 0);
    q.move_track(1, 1);
    assert_eq!(ids(&q), ["t1", "t2", "t3"]);
    assert_eq!(q.index(), Some(1));
}

// --- clear / jump ---

#[test]
fn clear_after_current_keeps_the_current_track_only() {
    let mut q = Queue::new(many(5), 1);
    q.clear_after_current();
    assert_eq!(ids(&q), ["t0", "t1"]);
    assert_eq!(q.index(), Some(1));
    assert_eq!(next_id(&q), None);
}

#[test]
fn clear_after_current_on_an_empty_queue_stays_empty() {
    let mut q = Queue::default();
    q.clear_after_current();
    assert!(q.tracks().is_empty());
    assert_eq!(q.index(), None);
}

#[test]
fn jump_to_makes_that_entry_current() {
    let mut q = Queue::new(tracks(), 0);
    assert_eq!(q.jump_to(2).unwrap().id, TrackId::new("t3"));
    assert_eq!(q.index(), Some(2));
}

#[test]
fn jump_to_out_of_range_is_a_no_op() {
    let mut q = Queue::new(tracks(), 1);
    assert!(q.jump_to(3).is_none());
    assert_eq!(q.index(), Some(1));
}

// --- shuffle ---

#[test]
fn shuffle_keeps_the_current_track_playing_and_puts_it_first() {
    let mut q = Queue::new(many(20), 7);
    assert_eq!(current_id(&q).as_deref(), Some("t7"));

    q.set_shuffle(true, 0xfeed);
    assert!(q.shuffle());
    assert_eq!(q.index(), Some(0));
    assert_eq!(
        current_id(&q).as_deref(),
        Some("t7"),
        "shuffling must not change what is playing"
    );
}

#[test]
fn a_shuffled_queue_plays_every_track_exactly_once_before_repeating() {
    let mut q = Queue::new(many(30), 0);
    q.set_shuffle(true, 0xabc_def);

    let mut seen: Vec<String> = ids(&q);
    assert_eq!(seen.len(), 30);
    seen.sort();
    seen.dedup();
    assert_eq!(
        seen.len(),
        30,
        "no track may appear twice in the play order"
    );

    let mut walked = vec![current_id(&q).unwrap()];
    while let Some(next) = q.advance() {
        walked.push(next.id.as_str().to_string());
    }
    assert_eq!(walked.len(), 30, "advancing must reach every track once");
    assert_eq!(walked, ids(&q));
}

#[test]
fn shuffling_actually_reorders_the_pending_tracks() {
    let mut q = Queue::new(many(30), 0);
    q.set_shuffle(true, 0x5eed);
    assert_ne!(
        ids(&q),
        many(30)
            .iter()
            .map(|t| t.id.as_str().to_string())
            .collect::<Vec<_>>()
    );
}

#[test]
fn turning_shuffle_off_restores_the_loaded_order_and_follows_the_current_track() {
    let original = many(12);
    let mut q = Queue::new(original.clone(), 3);
    q.set_shuffle(true, 0x1234);
    q.advance();
    q.advance();
    let playing = current_id(&q).unwrap();

    q.set_shuffle(false, 0);
    assert!(!q.shuffle());
    assert_eq!(
        ids(&q),
        original
            .iter()
            .map(|t| t.id.as_str().to_string())
            .collect::<Vec<_>>()
    );
    assert_eq!(
        current_id(&q),
        Some(playing),
        "the track that was playing must still be the current one"
    );
}

#[test]
fn setting_shuffle_to_what_it_already_is_does_not_reshuffle() {
    let mut q = Queue::new(many(20), 0);
    q.set_shuffle(true, 1);
    let order = ids(&q);
    q.set_shuffle(true, 999);
    assert_eq!(ids(&q), order);
}

#[test]
fn loading_a_new_queue_while_shuffled_shuffles_it_too() {
    let mut q = Queue::new(many(20), 0);
    q.set_shuffle(true, 11);
    q.set_repeat(RepeatMode::All);

    q.load(many(20), 0, 22);
    assert!(q.shuffle(), "shuffle must survive a new queue");
    assert_eq!(q.repeat(), RepeatMode::All);
    assert_eq!(q.index(), Some(0));
    assert_eq!(
        current_id(&q).as_deref(),
        Some("t0"),
        "the requested start track must still be the one playing"
    );
}

#[test]
fn tracks_enqueued_while_shuffled_survive_turning_shuffle_off() {
    let mut q = Queue::new(tracks(), 0);
    q.set_shuffle(true, 3);
    q.enqueue_next(vec![track("added")]);
    assert_eq!(next_id(&q).as_deref(), Some("added"));

    q.set_shuffle(false, 0);
    assert!(ids(&q).contains(&"added".to_string()));
    assert_eq!(ids(&q).len(), 4);
}

#[test]
fn a_track_removed_while_shuffled_does_not_come_back_when_shuffle_goes_off() {
    let mut q = Queue::new(tracks(), 0);
    q.set_shuffle(true, 4);
    let doomed = q.tracks()[2].id.as_str().to_string();
    q.remove(2);

    q.set_shuffle(false, 0);
    assert!(!ids(&q).contains(&doomed));
    assert_eq!(ids(&q).len(), 2);
}

#[test]
fn clearing_after_the_current_track_while_shuffled_also_clears_the_loaded_order() {
    let mut q = Queue::new(many(10), 0);
    q.set_shuffle(true, 6);
    q.clear_after_current();
    assert_eq!(q.tracks().len(), 1);

    q.set_shuffle(false, 0);
    assert_eq!(q.tracks().len(), 1, "the dropped tracks must stay dropped");
}

#[test]
fn shuffling_an_empty_queue_is_harmless_both_ways() {
    let mut q = Queue::default();
    q.set_shuffle(true, 1);
    assert!(q.shuffle());
    assert_eq!(q.index(), None);
    q.set_shuffle(false, 0);
    assert!(!q.shuffle());
    assert!(q.tracks().is_empty());
}
