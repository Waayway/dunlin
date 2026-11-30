//! Tiny model builders for `app-core`'s own unit tests. Not compiled into the library
//! (`#[cfg(test)]`): the app's shared fixtures live in `app-fakes`, which depends on this
//! crate and so cannot be used from inside it.

use crate::{Album, AlbumId, Artist, ArtistId, Quality, Track, TrackDuration, TrackId, TrackMeta};

pub fn track(id: &str, title: &str, artist: &str, explicit: bool) -> Track {
    Track {
        id: TrackId::new(id),
        title: title.to_string(),
        artist_id: ArtistId::new(artist),
        artist_name: artist.to_string(),
        album_id: AlbumId::new("album"),
        album_title: "Album".to_string(),
        track_number: 1,
        disc_number: 1,
        duration: TrackDuration::from_secs(210),
        quality: Quality::Lossless,
        explicit,
        ai: false,
        cover: None,
        meta: TrackMeta::default(),
    }
}

pub fn album(id: &str, title: &str, artist: &str, explicit: bool) -> Album {
    Album {
        id: AlbumId::new(id),
        title: title.to_string(),
        artist_id: ArtistId::new(artist),
        artist_name: artist.to_string(),
        release_year: Some(2024),
        track_count: 10,
        cover: None,
        explicit,
        ai: false,
        quality: Quality::Lossless,
    }
}

pub fn artist(id: &str, name: &str) -> Artist {
    Artist {
        id: ArtistId::new(id),
        name: name.to_string(),
        picture: None,
    }
}
