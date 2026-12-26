//! Test fixtures shared by this crate's modules: plain tracks with the two fields the
//! ranking actually reads (artist and release year) and nothing network-shaped anywhere.

use app_core::{AlbumId, ArtistId, Quality, Track, TrackDuration, TrackId, TrackMeta};

pub(crate) fn track(id: &str, artist: &str, year: u16) -> Track {
    Track {
        id: TrackId::new(id),
        title: format!("Track {id}"),
        artist_id: ArtistId::new(artist),
        artist_name: artist.to_string(),
        album_id: AlbumId::new(format!("{artist}-album")),
        album_title: format!("{artist} album"),
        track_number: 1,
        disc_number: 1,
        duration: TrackDuration::from_secs(200),
        quality: Quality::Lossless,
        explicit: false,
        ai: false,
        cover: None,
        meta: TrackMeta {
            popularity: 50,
            added_at: None,
            release_year: Some(year),
            ..TrackMeta::default()
        },
    }
}

/// A candidate TIDAL might hand back: the same shape, named apart from the queue's own
/// tracks so a test reads as "queue versus candidates".
pub(crate) fn candidate(id: &str, artist: &str, year: u16) -> Track {
    track(id, artist, year)
}

/// A queue in play order: `[("a1", 3)]` is three tracks by `a1` (`a1-1`, `a1-2`, `a1-3`)
/// with release years a year apart, so both the artist weights and the era have
/// something to work with.
pub(crate) fn queue(artists: &[(&str, usize)]) -> Vec<Track> {
    let mut tracks = Vec::new();
    for (artist, count) in artists {
        for at in 1..=*count {
            tracks.push(track(&format!("{artist}-{at}"), artist, 2014 + at as u16));
        }
    }
    tracks
}
