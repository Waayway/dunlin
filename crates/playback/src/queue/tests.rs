use app_core::{AlbumId, ArtistId, Quality, ShuffleMode, TrackDuration, TrackId};

use super::*;

fn track(id: &str) -> Track {
    Track {
        meta: Default::default(),
        id: TrackId::new(id),
        title: id.to_string(),
        artist_id: ArtistId::new("a1"),
        artist_name: "Artist".to_string(),
        album_id: AlbumId::new("al1"),
        album_title: "Album".to_string(),
        track_number: 1,
        disc_number: 1,
        duration: TrackDuration::from_secs(200),
        quality: Quality::Lossless,
        explicit: false,
        ai: false,
        cover: None,
    }
}

fn tracks() -> Vec<Track> {
    vec![track("t1"), track("t2"), track("t3")]
}

/// `track` puts every track on one artist and one album on purpose (the degenerate case
/// for the shuffle's spacing rule); this gives a track its own, so the modes have
/// something to group and space by.
fn solo(id: &str) -> Track {
    Track {
        artist_id: ArtistId::new(format!("artist-{id}")),
        album_id: AlbumId::new(format!("album-{id}")),
        ..track(id)
    }
}

fn many(count: usize) -> Vec<Track> {
    (0..count).map(|i| solo(&format!("t{i}"))).collect()
}

/// Three albums of three tracks, one artist each — what the run modes are about.
fn shelf() -> Vec<Track> {
    let mut tracks = Vec::new();
    for album in ["one", "two", "three"] {
        for number in 1..=3u32 {
            tracks.push(Track {
                artist_id: ArtistId::new(format!("artist-{album}")),
                album_id: AlbumId::new(album),
                track_number: number,
                ..track(&format!("{album}-{number}"))
            });
        }
    }
    tracks
}

fn ids(queue: &Queue) -> Vec<String> {
    queue
        .tracks()
        .iter()
        .map(|t| t.id.as_str().to_string())
        .collect()
}

fn user_ids(queue: &Queue) -> Vec<String> {
    queue
        .user_queue()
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

// --- user queue: order of play ---

#[test]
fn the_user_queue_plays_before_the_rest_of_the_context() {
    let mut q = Queue::new(tracks(), 0);
    q.enqueue_last(vec![track("u1"), track("u2")]);
    assert_eq!(next_id(&q).as_deref(), Some("u1"));

    assert_eq!(q.advance().unwrap().id, TrackId::new("u1"));
    assert_eq!(next_id(&q).as_deref(), Some("u2"));
    assert_eq!(q.advance().unwrap().id, TrackId::new("u2"));
    // The user queue has drained: the context resumes exactly where it left off.
    assert_eq!(next_id(&q).as_deref(), Some("t2"));
    assert_eq!(q.advance().unwrap().id, TrackId::new("t2"));
    assert_eq!(
        q.index(),
        Some(1),
        "the context index only moves once resumed"
    );
}

#[test]
fn play_next_twice_keeps_the_second_one_first() {
    let mut q = Queue::new(tracks(), 0);
    q.enqueue_next(vec![track("first-called")]);
    q.enqueue_next(vec![track("second-called")]);
    assert_eq!(user_ids(&q), ["second-called", "first-called"]);
    assert_eq!(next_id(&q).as_deref(), Some("second-called"));
}

#[test]
fn add_to_queue_twice_appends_in_call_order() {
    let mut q = Queue::new(tracks(), 0);
    q.enqueue_last(vec![track("a")]);
    q.enqueue_last(vec![track("b")]);
    assert_eq!(user_ids(&q), ["a", "b"]);
}

#[test]
fn a_user_queue_track_is_removed_once_played_and_never_repeats() {
    for mode in [RepeatMode::Off, RepeatMode::All, RepeatMode::One] {
        let mut q = Queue::new(tracks(), 2);
        q.set_repeat(mode);
        q.enqueue_last(vec![track("u1")]);
        assert_eq!(q.advance().unwrap().id, TrackId::new("u1"), "{mode:?}");
        assert!(
            user_ids(&q).is_empty(),
            "{mode:?}: a played user-queue track must be removed"
        );
        // It must not come back around even under repeat.
        assert_ne!(next_id(&q).as_deref(), Some("u1"), "{mode:?}");
    }
}

#[test]
fn a_user_queue_track_still_plays_at_the_end_of_the_context_with_repeat_off() {
    let mut q = Queue::new(tracks(), 2);
    q.enqueue_last(vec![track("u1")]);
    assert_eq!(
        next_id(&q).as_deref(),
        Some("u1"),
        "the user queue plays even though the context has nothing left under repeat off"
    );
    assert_eq!(q.advance().unwrap().id, TrackId::new("u1"));
    // The user queue is now empty and repeat is off at the context's last track: done.
    assert!(q.advance().is_none());
}

#[test]
fn a_user_queue_track_at_the_end_of_the_context_with_repeat_all_is_followed_by_the_wrap() {
    let mut q = Queue::new(tracks(), 2);
    q.set_repeat(RepeatMode::All);
    q.enqueue_last(vec![track("u1")]);
    assert_eq!(q.advance().unwrap().id, TrackId::new("u1"));
    assert_eq!(
        q.advance().unwrap().id,
        TrackId::new("t1"),
        "once the user queue drains, repeat-all wraps the context back to the start"
    );
    assert_eq!(q.index(), Some(0));
}

#[test]
fn peek_next_prefers_the_user_queue_over_the_context() {
    let mut q = Queue::new(tracks(), 0);
    assert_eq!(next_id(&q).as_deref(), Some("t2"));
    q.enqueue_last(vec![track("u1")]);
    assert_eq!(next_id(&q).as_deref(), Some("u1"));
}

// --- user queue: editing ---

#[test]
fn removing_a_user_queue_entry_does_not_disturb_the_others() {
    let mut q = Queue::new(tracks(), 0);
    q.enqueue_last(vec![track("a"), track("b"), track("c")]);
    q.remove_from_user_queue(1);
    assert_eq!(user_ids(&q), ["a", "c"]);
}

#[test]
fn removing_a_user_queue_entry_out_of_range_is_a_no_op() {
    let mut q = Queue::new(tracks(), 0);
    q.enqueue_last(vec![track("a")]);
    q.remove_from_user_queue(9);
    assert_eq!(user_ids(&q), ["a"]);
}

#[test]
fn moving_in_the_user_queue_reorders_it() {
    let mut q = Queue::new(tracks(), 0);
    q.enqueue_last(vec![track("a"), track("b"), track("c")]);
    q.move_in_user_queue(2, 0);
    assert_eq!(user_ids(&q), ["c", "a", "b"]);
}

#[test]
fn clearing_the_user_queue_leaves_the_context_untouched() {
    let mut q = Queue::new(tracks(), 0);
    q.enqueue_last(vec![track("a"), track("b")]);
    q.clear_user_queue();
    assert!(user_ids(&q).is_empty());
    assert_eq!(ids(&q), ["t1", "t2", "t3"]);
}

#[test]
fn jumping_into_the_user_queue_plays_that_entry_and_discards_the_ones_before_it() {
    let mut q = Queue::new(tracks(), 0);
    q.enqueue_last(vec![track("a"), track("b"), track("c")]);
    assert_eq!(q.jump_to_user_queue(1).unwrap().id, TrackId::new("b"));
    assert_eq!(current_id(&q).as_deref(), Some("b"));
    assert_eq!(
        user_ids(&q),
        ["c"],
        "entries skipped over by the jump are gone, the rest still follow"
    );
}

#[test]
fn jumping_into_the_user_queue_out_of_range_is_a_no_op() {
    let mut q = Queue::new(tracks(), 0);
    q.enqueue_last(vec![track("a")]);
    assert!(q.jump_to_user_queue(5).is_none());
    assert_eq!(user_ids(&q), ["a"]);
}

#[test]
fn jumping_into_the_context_abandons_a_playing_user_queue_track() {
    let mut q = Queue::new(tracks(), 0);
    q.enqueue_last(vec![track("a")]);
    q.advance();
    assert_eq!(current_id(&q).as_deref(), Some("a"));

    assert_eq!(q.jump_to(2).unwrap().id, TrackId::new("t3"));
    assert_eq!(current_id(&q).as_deref(), Some("t3"));
}

#[test]
fn previous_during_a_user_queue_track_returns_to_the_context_resume_point() {
    let mut q = Queue::new(tracks(), 1);
    q.enqueue_next(vec![track("a")]);
    q.advance();
    assert_eq!(current_id(&q).as_deref(), Some("a"));

    assert_eq!(
        q.move_to_previous().unwrap().id,
        TrackId::new("t2"),
        "previous should resume the context where the user queue interrupted it"
    );
    assert_eq!(
        q.index(),
        Some(1),
        "the context index must not move further back"
    );
}

#[test]
fn removing_the_context_resume_point_does_not_interrupt_a_playing_user_queue_track() {
    let mut q = Queue::new(tracks(), 1);
    q.enqueue_next(vec![track("a")]);
    q.advance();
    assert_eq!(current_id(&q).as_deref(), Some("a"));

    assert!(
        !q.remove(1),
        "removing the context's resume point must not report the current track as dropped"
    );
    assert_eq!(
        current_id(&q).as_deref(),
        Some("a"),
        "playback is undisturbed"
    );
}

#[test]
fn shuffle_leaves_the_user_queue_alone() {
    let mut q = Queue::new(many(10), 0);
    q.enqueue_last(vec![track("u1"), track("u2")]);
    q.set_shuffle(ShuffleMode::Tracks, 0xfeed);
    assert_eq!(user_ids(&q), ["u1", "u2"]);
    q.set_shuffle(ShuffleMode::Off, 0);
    assert_eq!(user_ids(&q), ["u1", "u2"]);
}

#[test]
fn enqueueing_into_a_truly_empty_queue_makes_the_first_track_current() {
    let mut q = Queue::default();
    assert!(q.enqueue_next(tracks()));
    assert_eq!(
        q.index(),
        None,
        "there is no context loaded, so the context index stays empty"
    );
    assert_eq!(current_id(&q).as_deref(), Some("t1"));
    assert_eq!(user_ids(&q), ["t2", "t3"]);

    let mut q = Queue::default();
    assert!(q.enqueue_last(tracks()));
    assert_eq!(current_id(&q).as_deref(), Some("t1"));
    assert_eq!(user_ids(&q), ["t2", "t3"]);
}

#[test]
fn enqueueing_nothing_is_a_no_op() {
    let mut q = Queue::new(tracks(), 0);
    assert!(!q.enqueue_next(Vec::new()));
    assert!(!q.enqueue_last(Vec::new()));
    assert_eq!(ids(&q), ["t1", "t2", "t3"]);
    assert!(user_ids(&q).is_empty());
}

/// Owner decision (phase 34): a "Play next"/"Add to queue" list survives starting
/// something else — it used to be cleared here, tied to the context it was built
/// against, until the owner decided a manually built list is the listener's own and
/// should outlive the context that happened to be playing when they built it.
#[test]
fn loading_a_new_context_keeps_the_user_queue() {
    let mut q = Queue::new(tracks(), 0);
    q.enqueue_last(vec![track("kept")]);
    q.load(many(3), 0, 0);
    assert_eq!(user_ids(&q), ["kept"]);
}

/// The one exception: a user-queue track actually playing is abandoned, same as a
/// context jump would abandon it — the newly loaded context's own `start_index`
/// becomes current, not whatever the user queue was mid-playing.
#[test]
fn loading_a_new_context_abandons_a_playing_user_queue_track_but_keeps_the_rest() {
    let mut q = Queue::new(tracks(), 0);
    q.enqueue_last(vec![track("playing"), track("kept")]);
    q.advance();
    assert_eq!(current_id(&q).as_deref(), Some("playing"));

    q.load(many(3), 1, 0);

    assert_eq!(
        user_ids(&q),
        ["kept"],
        "the one that was playing is gone, not requeued"
    );
    assert!(q.current_user_track().is_none());
    assert_eq!(
        current_id(&q).as_deref(),
        Some("t1"),
        "the new context's own start index"
    );
}

/// `clear_user_queue` and sign-out (the player's own `load_queue(Vec::new(), ...)`
/// plus an explicit `clear_user_queue` call, see `app-ui`/`dunlin-core`) are the only
/// two things that still empty it outright.
#[test]
fn clear_user_queue_still_empties_it() {
    let mut q = Queue::new(tracks(), 0);
    q.enqueue_last(vec![track("stale")]);
    q.clear_user_queue();
    assert!(user_ids(&q).is_empty());
}

#[test]
fn restoring_a_queue_puts_the_user_queue_back_too() {
    let mut q = Queue::default();
    q.restore(tracks(), 1, vec![track("u1")], 0);
    assert_eq!(q.index(), Some(1));
    assert_eq!(user_ids(&q), ["u1"]);
    assert_eq!(current_id(&q).as_deref(), Some("t2"));
}

// --- remove / move while playing (context) ---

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

// --- clear / jump (context) ---

#[test]
fn clear_after_current_keeps_the_current_track_only() {
    let mut q = Queue::new(many(5), 1);
    q.clear_after_current();
    assert_eq!(ids(&q), ["t0", "t1"]);
    assert_eq!(q.index(), Some(1));
    assert_eq!(next_id(&q), None);
}

#[test]
fn clear_after_current_does_not_touch_the_user_queue() {
    let mut q = Queue::new(many(5), 1);
    q.enqueue_last(vec![track("u1")]);
    q.clear_after_current();
    assert_eq!(user_ids(&q), ["u1"]);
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

    q.set_shuffle(ShuffleMode::Tracks, 0xfeed);
    assert!(q.shuffle().is_on());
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
    q.set_shuffle(ShuffleMode::Tracks, 0xabc_def);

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
    q.set_shuffle(ShuffleMode::Tracks, 0x5eed);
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
    q.set_shuffle(ShuffleMode::Tracks, 0x1234);
    q.advance();
    q.advance();
    let playing = current_id(&q).unwrap();

    q.set_shuffle(ShuffleMode::Off, 0);
    assert_eq!(q.shuffle(), ShuffleMode::Off);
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
    q.set_shuffle(ShuffleMode::Tracks, 1);
    let order = ids(&q);
    q.set_shuffle(ShuffleMode::Tracks, 999);
    assert_eq!(ids(&q), order);
}

#[test]
fn loading_a_new_queue_while_shuffled_shuffles_it_too() {
    let mut q = Queue::new(many(20), 0);
    q.set_shuffle(ShuffleMode::Tracks, 11);
    q.set_repeat(RepeatMode::All);

    q.load(many(20), 0, 22);
    assert!(q.shuffle().is_on(), "shuffle must survive a new queue");
    assert_eq!(q.repeat(), RepeatMode::All);
    assert_eq!(q.index(), Some(0));
    assert_eq!(
        current_id(&q).as_deref(),
        Some("t0"),
        "the requested start track must still be the one playing"
    );
}

#[test]
fn a_track_removed_while_shuffled_does_not_come_back_when_shuffle_goes_off() {
    let mut q = Queue::new(tracks(), 0);
    q.set_shuffle(ShuffleMode::Tracks, 4);
    let doomed = q.tracks()[2].id.as_str().to_string();
    q.remove(2);

    q.set_shuffle(ShuffleMode::Off, 0);
    assert!(!ids(&q).contains(&doomed));
    assert_eq!(ids(&q).len(), 2);
}

#[test]
fn clearing_after_the_current_track_while_shuffled_also_clears_the_loaded_order() {
    let mut q = Queue::new(many(10), 0);
    q.set_shuffle(ShuffleMode::Tracks, 6);
    q.clear_after_current();
    assert_eq!(q.tracks().len(), 1);

    q.set_shuffle(ShuffleMode::Off, 0);
    assert_eq!(q.tracks().len(), 1, "the dropped tracks must stay dropped");
}

#[test]
fn a_reshuffle_keeps_the_current_track_and_everything_already_played() {
    let mut q = Queue::new(many(14), 0);
    q.set_shuffle(ShuffleMode::Tracks, 0x1111);
    q.advance();
    q.advance();
    let before = ids(&q);
    let playing = current_id(&q);

    q.reshuffle(0x2222);
    assert_eq!(current_id(&q), playing, "the track playing must play on");
    assert_eq!(q.index(), Some(2));
    assert_eq!(
        ids(&q)[..3],
        before[..3],
        "what has already played this cycle must stay where it played"
    );
    let mut pending = ids(&q)[3..].to_vec();
    assert_ne!(
        pending,
        before[3..],
        "the rest has to actually be reordered"
    );
    pending.sort();
    let mut was = before[3..].to_vec();
    was.sort();
    assert_eq!(pending, was, "a reshuffle may not lose or add a track");
}

#[test]
fn a_reshuffle_with_shuffle_off_leaves_the_loaded_order_alone() {
    let mut q = Queue::new(many(10), 3);
    let before = ids(&q);
    q.reshuffle(0x3333);
    assert_eq!(ids(&q), before);
    assert_eq!(q.index(), Some(3));
}

#[test]
fn switching_between_shuffle_modes_carries_the_cycle_on() {
    let mut q = Queue::new(shelf(), 0);
    q.set_shuffle(ShuffleMode::Tracks, 0x4444);
    q.advance();
    let played = ids(&q)[..2].to_vec();
    let playing = current_id(&q);

    q.set_shuffle(ShuffleMode::AlbumRuns, 0x5555);
    assert_eq!(q.shuffle(), ShuffleMode::AlbumRuns);
    assert_eq!(current_id(&q), playing);
    assert_eq!(ids(&q)[..2], played[..]);
    let mut all = ids(&q);
    all.sort();
    all.dedup();
    assert_eq!(all.len(), 9, "the cycle still covers every track once");
}

#[test]
fn an_album_runs_shuffle_keeps_each_album_whole() {
    let mut q = Queue::new(shelf(), 0);
    q.set_shuffle(ShuffleMode::AlbumRuns, 0x6666);
    let albums: Vec<String> = q
        .tracks()
        .iter()
        .map(|t| t.album_id.as_str().to_string())
        .collect();
    let mut blocks: Vec<&String> = Vec::new();
    for album in &albums {
        if blocks.last() != Some(&album) {
            blocks.push(album);
        }
    }
    assert_eq!(blocks.len(), 3, "an album was split up: {albums:?}");
}

#[test]
fn wrapping_round_under_repeat_all_starts_a_fresh_cycle_in_a_fresh_order() {
    let mut q = Queue::new(many(12), 0);
    q.set_shuffle(ShuffleMode::Tracks, 0x7777);
    q.set_repeat(RepeatMode::All);
    let first_cycle = ids(&q);

    // Walk to the last track of this cycle.
    for _ in 1..12 {
        q.advance();
    }
    assert_eq!(q.index(), Some(11));
    assert_eq!(
        q.peek_next(),
        None,
        "the next cycle's order is not drawn until the queue gets there"
    );

    assert!(q.advance().is_some(), "repeat-all must carry on");
    assert_eq!(q.index(), Some(0));
    let second_cycle = ids(&q);
    assert_ne!(
        second_cycle, first_cycle,
        "a new cycle must not replay the order of the one that just ended"
    );
    let mut covered = second_cycle.clone();
    covered.sort();
    covered.dedup();
    assert_eq!(covered.len(), 12, "the new cycle must cover every track");

    // And the new cycle really does walk every track once.
    let mut walked = vec![current_id(&q).unwrap_or_default()];
    for _ in 1..12 {
        walked.push(
            q.advance()
                .map(|t| t.id.as_str().to_string())
                .unwrap_or_default(),
        );
    }
    assert_eq!(walked, second_cycle);
}

#[test]
fn an_unshuffled_queue_wrapping_round_keeps_its_loaded_order_and_its_prefetch() {
    let mut q = Queue::new(many(4), 3);
    q.set_repeat(RepeatMode::All);
    let before = ids(&q);
    assert_eq!(
        next_id(&q).as_deref(),
        Some("t0"),
        "with shuffle off the wrap target is known, so it stays prefetchable"
    );
    q.advance();
    assert_eq!(q.index(), Some(0));
    assert_eq!(ids(&q), before, "an unshuffled queue is never reordered");
}

#[test]
fn skipping_past_the_end_of_a_shuffled_cycle_also_starts_a_new_one() {
    let mut q = Queue::new(many(8), 7);
    q.set_shuffle(ShuffleMode::Tracks, 0x8888);
    q.set_repeat(RepeatMode::All);
    // Shuffle moved the current track to the front, so walk back to the end first.
    for _ in 1..8 {
        q.skip_next();
    }
    let first_cycle = ids(&q);
    assert_eq!(q.index(), Some(7));

    q.skip_next();
    assert_eq!(q.index(), Some(0));
    assert_ne!(ids(&q), first_cycle);
}

#[test]
fn shuffling_an_empty_queue_is_harmless_both_ways() {
    let mut q = Queue::default();
    q.set_shuffle(ShuffleMode::Tracks, 1);
    assert!(q.shuffle().is_on());
    assert_eq!(q.index(), None);
    q.set_shuffle(ShuffleMode::Off, 0);
    assert_eq!(q.shuffle(), ShuffleMode::Off);
    assert!(q.tracks().is_empty());
}

use app_core::QueueOrigin;

#[test]
fn a_freshly_loaded_queue_is_all_context_origin() {
    let q = Queue::new(tracks(), 0);
    assert!(
        q.origins()
            .iter()
            .all(|origin| *origin == QueueOrigin::Context)
    );
    assert_eq!(q.origins().len(), q.tracks().len());
}

#[test]
fn appended_autoplay_tracks_are_marked_as_such_and_kept_at_the_end() {
    let mut q = Queue::new(tracks(), 2);
    q.append_autoplay(vec![track("auto1"), track("auto2")]);
    assert_eq!(ids(&q), vec!["t1", "t2", "t3", "auto1", "auto2"]);
    assert_eq!(
        q.origins(),
        &[
            QueueOrigin::Context,
            QueueOrigin::Context,
            QueueOrigin::Context,
            QueueOrigin::Autoplay,
            QueueOrigin::Autoplay,
        ]
    );
}

#[test]
fn appending_no_autoplay_tracks_is_a_no_op() {
    let mut q = Queue::new(tracks(), 0);
    q.append_autoplay(Vec::new());
    assert_eq!(q.tracks().len(), 3);
    assert_eq!(q.origins().len(), 3);
}

#[test]
fn autoplay_origin_survives_remove_move_and_truncate() {
    let mut q = Queue::new(tracks(), 0);
    q.append_autoplay(vec![track("auto1")]);
    assert_eq!(q.origins().last(), Some(&QueueOrigin::Autoplay));

    q.move_track(3, 1);
    assert_eq!(
        ids(&q),
        vec!["t1", "auto1", "t2", "t3"],
        "the move landed where expected"
    );
    assert_eq!(q.origins()[1], QueueOrigin::Autoplay);

    q.remove(0);
    assert_eq!(ids(&q), vec!["auto1", "t2", "t3"]);
    assert_eq!(q.origins()[0], QueueOrigin::Autoplay);
}

#[test]
fn autoplay_origin_survives_a_shuffle_and_unshuffle_round_trip() {
    let mut q = Queue::new(many(4), 1);
    q.append_autoplay(vec![solo("auto1")]);
    q.set_shuffle(ShuffleMode::Tracks, 0x1234);
    let autoplay_still_tagged =
        q.tracks().iter().zip(q.origins()).any(|(track, origin)| {
            track.id.as_str() == "auto1" && *origin == QueueOrigin::Autoplay
        });
    assert!(autoplay_still_tagged, "shuffling must not lose the tag");

    q.set_shuffle(ShuffleMode::Off, 0);
    assert_eq!(
        ids(&q),
        vec!["t0", "t1", "t2", "t3", "auto1"],
        "the loaded order, autoplay tail included, comes back"
    );
    assert_eq!(q.origins().last(), Some(&QueueOrigin::Autoplay));
}

#[test]
fn reloading_the_queue_clears_every_autoplay_origin() {
    let mut q = Queue::new(tracks(), 0);
    q.append_autoplay(vec![track("auto1")]);
    q.load(tracks(), 0, 0);
    assert!(
        q.origins()
            .iter()
            .all(|origin| *origin == QueueOrigin::Context)
    );
}
