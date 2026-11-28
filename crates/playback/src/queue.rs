use app_core::Track;

/// Pure queue/index bookkeeping: no repeat mode exists yet, so advancing past the last
/// track or retreating past the first is always a no-op rather than a wraparound.
#[derive(Debug, Clone, Default)]
pub(crate) struct Queue {
    tracks: Vec<Track>,
    index: Option<usize>,
}

impl Queue {
    pub(crate) fn new(tracks: Vec<Track>, start_index: usize) -> Self {
        let index = if tracks.is_empty() {
            None
        } else {
            Some(start_index.min(tracks.len() - 1))
        };
        Self { tracks, index }
    }

    pub(crate) fn tracks(&self) -> &[Track] {
        &self.tracks
    }

    pub(crate) fn index(&self) -> Option<usize> {
        self.index
    }

    pub(crate) fn current(&self) -> Option<&Track> {
        self.index.and_then(|i| self.tracks.get(i))
    }

    pub(crate) fn peek_next(&self) -> Option<&Track> {
        self.index.and_then(|i| self.tracks.get(i + 1))
    }

    /// Moves to the next track and returns it, or leaves the index untouched and
    /// returns `None` if already on the last track (no repeat/wraparound).
    pub(crate) fn advance(&mut self) -> Option<&Track> {
        let next = self.index? + 1;
        if next >= self.tracks.len() {
            return None;
        }
        self.index = Some(next);
        self.current()
    }

    /// Moves to the previous track and returns it, or leaves the index untouched and
    /// returns `None` if already on the first track.
    pub(crate) fn move_to_previous(&mut self) -> Option<&Track> {
        let current = self.index?;
        if current == 0 {
            return None;
        }
        self.index = Some(current - 1);
        self.current()
    }
}

#[cfg(test)]
mod tests {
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

    #[test]
    fn starts_at_the_requested_index() {
        let q = Queue::new(tracks(), 1);
        assert_eq!(q.index(), Some(1));
        assert_eq!(q.current().unwrap().id, TrackId::new("t2"));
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
        assert_eq!(q.peek_next().unwrap().id, TrackId::new("t2"));
        assert_eq!(q.index(), Some(0));
    }

    #[test]
    fn advance_moves_forward_through_the_queue() {
        let mut q = Queue::new(tracks(), 0);
        assert_eq!(q.advance().unwrap().id, TrackId::new("t2"));
        assert_eq!(q.advance().unwrap().id, TrackId::new("t3"));
    }

    #[test]
    fn advance_at_the_last_track_is_a_no_op_not_a_wraparound() {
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
    fn move_to_previous_at_the_first_track_is_a_no_op_not_a_wraparound() {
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
}
