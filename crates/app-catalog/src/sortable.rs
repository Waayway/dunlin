use app_core::{RecordedPlay, Track};

/// One row of a sortable track list, seen through the sort model's eyes.
///
/// A trait rather than a function over `Track` because the history page's rows are
/// `RecordedPlay`, not `Track`: both kinds of row carry a title, an artist, an album and
/// a length, so both can be sorted by the same code and the same remembered choice.
/// Implementations are cheap accessors — no allocation, so the comparator can call them
/// per comparison.
pub trait Sortable {
    fn sort_title(&self) -> &str;
    fn sort_artist(&self) -> &str;
    fn sort_album(&self) -> &str;
    fn sort_duration_secs(&self) -> u64;
    /// `None` where this kind of row has no such date at all; see
    /// [`crate::SortField::DateAdded`].
    fn sort_added_at(&self) -> Option<u64>;
    fn sort_release_year(&self) -> Option<u16>;
    fn sort_popularity(&self) -> u32;
    /// The row's own id: the tie-break that makes an ordering deterministic rather than
    /// "whatever the input order happened to be".
    fn sort_id(&self) -> &str;
}

impl Sortable for Track {
    fn sort_title(&self) -> &str {
        &self.title
    }

    fn sort_artist(&self) -> &str {
        &self.artist_name
    }

    fn sort_album(&self) -> &str {
        &self.album_title
    }

    fn sort_duration_secs(&self) -> u64 {
        self.duration.as_secs()
    }

    fn sort_added_at(&self) -> Option<u64> {
        self.meta.added_at
    }

    fn sort_release_year(&self) -> Option<u16> {
        self.meta.release_year
    }

    fn sort_popularity(&self) -> u32 {
        self.meta.popularity
    }

    fn sort_id(&self) -> &str {
        self.id.as_str()
    }
}

/// A history row. Its "date added" is when it was played (the history page labels it
/// "Date played"); a local play carries no popularity or release year, so those two sort
/// as unknown — which is why [`crate::TrackListKind::History`] does not offer them.
impl Sortable for RecordedPlay {
    fn sort_title(&self) -> &str {
        &self.play.title
    }

    fn sort_artist(&self) -> &str {
        &self.play.artist_name
    }

    fn sort_album(&self) -> &str {
        &self.play.album_title
    }

    fn sort_duration_secs(&self) -> u64 {
        self.play.duration.as_secs()
    }

    fn sort_added_at(&self) -> Option<u64> {
        Some(self.play.played_at)
    }

    fn sort_release_year(&self) -> Option<u16> {
        None
    }

    fn sort_popularity(&self) -> u32 {
        0
    }

    fn sort_id(&self) -> &str {
        self.play.track.as_str()
    }
}
