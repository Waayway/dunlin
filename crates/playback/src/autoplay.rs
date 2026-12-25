use app_core::{RepeatMode, Track};

use crate::queue::Queue;

/// Whether a track that just started should kick off an autoplay fetch (phase 25/D18):
/// the setting is on, nothing is already in flight for this queue end, repeat is off
/// (autoplay only replaces "the queue stops"; `RepeatMode::All`/`One` never stop on
/// their own), and there is truly nothing queued after this track — not a context track,
/// not a pending user-queue entry. `queue.current()` is also required so a queue that
/// is itself empty (nothing to seed from) never fires.
pub(crate) fn should_fetch(queue: &Queue, enabled: bool, already_in_flight: bool) -> bool {
    enabled
        && !already_in_flight
        && queue.repeat() == RepeatMode::Off
        && queue.peek_next().is_none()
        && queue.current().is_some()
}

/// The finished queue as one seed list, ending at the playhead: whatever is still to
/// come first (nothing, by the time [`should_fetch`] allows this to be called), then
/// everything up to and including the track that just started. Mirrors `app-ui`'s manual
/// "Start radio" seed (`radio_action::radio_seed_tracks`) so a chained autoplay fetch and
/// a manual radio built from the same queue weigh it the same way.
pub(crate) fn seed_tracks(queue: &Queue) -> Vec<Track> {
    let mut tracks = Vec::new();
    match queue.index() {
        Some(index) if index < queue.tracks().len() => {
            tracks.extend(queue.tracks()[index + 1..].iter().cloned());
            tracks.extend(queue.tracks()[..=index].iter().cloned());
        }
        _ => tracks.extend(queue.tracks().iter().cloned()),
    }
    if let Some(playing) = queue.current_user_track() {
        tracks.push(playing.clone());
    }
    tracks
}

#[cfg(test)]
mod tests {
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

    fn tracks(n: usize) -> Vec<Track> {
        (0..n).map(|i| track(&format!("t{i}"))).collect()
    }

    #[test]
    fn fetches_only_at_the_true_end_with_autoplay_on_and_repeat_off() {
        let mut q = Queue::new(tracks(3), 2);
        assert!(should_fetch(&q, true, false), "at the last track");

        q.jump_to(1);
        assert!(
            !should_fetch(&q, true, false),
            "a context track is still to come"
        );
    }

    #[test]
    fn disabled_or_already_in_flight_never_fetches() {
        let q = Queue::new(tracks(3), 2);
        assert!(!should_fetch(&q, false, false), "the setting is off");
        assert!(!should_fetch(&q, true, true), "a fetch is already running");
    }

    #[test]
    fn repeat_all_or_one_never_fetches() {
        let mut q = Queue::new(tracks(3), 2);
        q.set_repeat(RepeatMode::All);
        assert!(!should_fetch(&q, true, false));
        q.set_repeat(RepeatMode::One);
        assert!(!should_fetch(&q, true, false));
    }

    #[test]
    fn a_pending_user_queue_track_is_still_something_to_come() {
        let mut q = Queue::new(tracks(1), 0);
        q.enqueue_last(vec![track("later")]);
        assert!(!should_fetch(&q, true, false));
    }

    #[test]
    fn an_empty_queue_has_nothing_to_seed_from() {
        let q = Queue::default();
        assert!(!should_fetch(&q, true, false));
    }

    #[test]
    fn the_seed_ends_on_the_track_playing_now() {
        let q = Queue::new(tracks(3), 2);
        let seed = seed_tracks(&q);
        assert_eq!(seed.last().map(|t| t.id.as_str()), Some("t2"));
        assert_eq!(seed.len(), 3);
    }

    #[test]
    fn the_seed_still_works_through_a_shuffled_cycle() {
        let mut q = Queue::new(tracks(4), 0);
        q.set_shuffle(ShuffleMode::Tracks, 0xABCD);
        for _ in 0..3 {
            q.advance();
        }
        let seed = seed_tracks(&q);
        assert_eq!(seed.len(), 4);
        assert_eq!(
            seed.last().map(|t| t.id.clone()),
            q.current().map(|t| t.id.clone())
        );
    }
}
