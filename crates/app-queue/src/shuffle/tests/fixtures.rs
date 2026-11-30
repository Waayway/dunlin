use app_core::{AlbumId, ArtistId, Quality, Track, TrackDuration, TrackId};

/// A track carrying the three things a shuffle looks at — its artist, its album and
/// where it sits on that album — with plausible filler for everything else. The id is
/// `"<album>-<number>"`, so an assertion failure names the track it tripped on.
pub(super) fn track(artist: &str, album: &str, number: u32) -> Track {
    Track {
        id: TrackId::new(format!("{album}-{number}")),
        title: format!("{album} {number}"),
        artist_id: ArtistId::new(artist),
        artist_name: artist.to_string(),
        album_id: AlbumId::new(album),
        album_title: album.to_string(),
        track_number: number,
        disc_number: 1,
        duration: TrackDuration::from_secs(200),
        quality: Quality::Lossless,
        explicit: false,
        ai: false,
        cover: None,
        meta: Default::default(),
    }
}

/// `(artist, album, track number)` triples in one call.
pub(super) fn queue(spec: &[(&str, &str, u32)]) -> Vec<Track> {
    spec.iter()
        .map(|(artist, album, number)| track(artist, album, *number))
        .collect()
}

/// `count` tracks by `artist`, each on its own album — a queue of singles, which is the
/// shape the spacing rule is about.
pub(super) fn singles(artist: &str, count: u32) -> Vec<Track> {
    (1..=count)
        .map(|number| track(artist, &format!("{artist}{number}"), number))
        .collect()
}

/// `albums` albums of `per_album` tracks each, one artist per album, named `A`, `B`, ...
pub(super) fn library(albums: usize, per_album: u32) -> Vec<Track> {
    let mut tracks = Vec::new();
    for album in 0..albums {
        let name = (b'A' + album as u8) as char;
        for number in 1..=per_album {
            tracks.push(track(
                &format!("artist-{name}"),
                &format!("album-{name}"),
                number,
            ));
        }
    }
    tracks
}

pub(super) fn ids(tracks: &[Track]) -> Vec<String> {
    tracks.iter().map(|t| t.id.to_string()).collect()
}

pub(super) fn artists(tracks: &[Track]) -> Vec<String> {
    tracks.iter().map(|t| t.artist_id.to_string()).collect()
}

pub(super) fn albums(tracks: &[Track]) -> Vec<String> {
    tracks.iter().map(|t| t.album_id.to_string()).collect()
}

/// How many times the same artist lands back to back in `tracks`.
pub(super) fn artist_clashes(tracks: &[Track]) -> usize {
    tracks
        .windows(2)
        .filter(|pair| pair.first().map(|t| &t.artist_id) == pair.last().map(|t| &t.artist_id))
        .count()
}

/// Whether `tracks` holds every element of `expected` exactly once.
pub(super) fn is_permutation_of(tracks: &[Track], expected: &[Track]) -> bool {
    let mut got = ids(tracks);
    let mut want = ids(expected);
    got.sort_unstable();
    want.sort_unstable();
    got == want
}
