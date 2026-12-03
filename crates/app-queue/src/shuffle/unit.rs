use app_core::{AlbumId, ArtistId, ShuffleMode, Track, TrackId};

/// One block the shuffle moves around as a whole: a single track in
/// [`ShuffleMode::Tracks`], everything by one album in [`ShuffleMode::AlbumRuns`],
/// everything by one artist in [`ShuffleMode::ArtistRuns`].
///
/// A run is grouped by id across the *whole* queue rather than only where the loaded
/// order happens to put two tracks side by side: that keeps "album runs" meaning the
/// same thing when the mode is switched on halfway through a queue that is already
/// shuffled, where no two tracks of an album are adjacent any more.
pub(super) struct Unit {
    pub(super) tracks: Vec<Track>,
    /// The artist the unit starts on — the one a boundary has to keep away from the
    /// unit before it.
    pub(super) first_artist: ArtistId,
    /// The artist the unit ends on. The same as `first_artist` for everything except a
    /// multi-artist album run (a compilation).
    pub(super) last_artist: ArtistId,
    /// The album the unit starts on — what the spread groups by inside an artist, so an
    /// artist's own albums get spread along the artist's sequence rather than played in
    /// the order they happened to be added.
    pub(super) first_album: AlbumId,
}

impl Unit {
    /// `None` when `tracks` is empty, which is what keeps the artist and album fields
    /// free of `Option` (and this module free of indexing) everywhere else.
    fn new(tracks: Vec<Track>) -> Option<Self> {
        let first = tracks.first()?;
        let first_artist = first.artist_id.clone();
        let first_album = first.album_id.clone();
        let last_artist = tracks.last()?.artist_id.clone();
        Some(Self {
            tracks,
            first_artist,
            last_artist,
            first_album,
        })
    }

    /// Rotates the unit so `track` plays first and the rest of the run follows it,
    /// wrapping round to the run's start: turning on "keep album runs" halfway through
    /// an album plays on from where you are and picks up the earlier tracks at the end
    /// of the run, rather than jumping back to track 1.
    pub(super) fn rotate_to(&mut self, track: &TrackId) {
        let Some(at) = self.tracks.iter().position(|t| &t.id == track) else {
            return;
        };
        self.tracks.rotate_left(at);
        if let Some(first) = self.tracks.first() {
            self.first_artist = first.artist_id.clone();
            self.first_album = first.album_id.clone();
        }
        if let Some(last) = self.tracks.last() {
            self.last_artist = last.artist_id.clone();
        }
    }

    pub(super) fn contains(&self, track: &TrackId) -> bool {
        self.tracks.iter().any(|t| &t.id == track)
    }
}

/// Cuts `tracks` into the units `mode` shuffles, in the order the groups first appear
/// (so the result is deterministic before a single random number is drawn).
///
/// Within a run the tracks are put back in listening order — disc and track number for
/// an album, album by album for an artist — so a run plays like the album it is, not
/// like the order the queue happened to be in.
pub(super) fn units(tracks: &[Track], mode: ShuffleMode) -> Vec<Unit> {
    match mode {
        ShuffleMode::Off | ShuffleMode::Tracks => tracks
            .iter()
            .cloned()
            .filter_map(|track| Unit::new(vec![track]))
            .collect(),
        ShuffleMode::AlbumRuns => runs(tracks, |track| track.album_id.as_str().to_string()),
        ShuffleMode::ArtistRuns => runs(tracks, |track| track.artist_id.as_str().to_string()),
    }
}

/// Groups by `key`, keeping the groups in order of first appearance and sorting each
/// group into listening order.
fn runs(tracks: &[Track], key: impl Fn(&Track) -> String) -> Vec<Unit> {
    let mut keys: Vec<String> = Vec::new();
    let mut groups: Vec<Vec<Track>> = Vec::new();
    for track in tracks {
        let track_key = key(track);
        match keys
            .iter()
            .position(|seen| seen == &track_key)
            .and_then(|at| groups.get_mut(at))
        {
            Some(group) => group.push(track.clone()),
            None => {
                keys.push(track_key);
                groups.push(vec![track.clone()]);
            }
        }
    }
    groups
        .into_iter()
        .filter_map(|mut group| {
            group.sort_by(|a, b| listening_order(a).cmp(&listening_order(b)));
            Unit::new(group)
        })
        .collect()
}

/// Album, then disc, then track number, with the id as the last tie-break so the sort
/// is total (two pressings of the same track number stay in a fixed order).
fn listening_order(track: &Track) -> (&str, u32, u32, &str) {
    (
        track.album_id.as_str(),
        track.disc_number,
        track.track_number,
        track.id.as_str(),
    )
}
