use app_core::{Album, AlbumId, ArtistId};

/// (album id, title, artist id, artist name, year, track count)
pub const ALBUMS: [(&str, &str, &str, &str, u16, u32); 8] = [
    (
        "album-amber-static",
        "Amber Static",
        "artist-nova-fenwick",
        "Nova Fenwick",
        2021,
        5,
    ),
    (
        "album-low-tide-radio",
        "Low Tide Radio",
        "artist-nova-fenwick",
        "Nova Fenwick",
        2023,
        5,
    ),
    (
        "album-paper-weather",
        "Paper Weather",
        "artist-marigold-sirens",
        "The Marigold Sirens",
        2019,
        5,
    ),
    (
        "album-sundown-freight",
        "Sundown Freight",
        "artist-dustbowl-radio",
        "Dustbowl Radio",
        2022,
        5,
    ),
    (
        "album-gravel-hymn",
        "Gravel Hymn",
        "artist-dustbowl-radio",
        "Dustbowl Radio",
        2024,
        5,
    ),
    (
        "album-analog-ghosts",
        "Analog Ghosts",
        "artist-kilo-static",
        "Kilo Static",
        2020,
        5,
    ),
    (
        "album-bluebird-lane",
        "Bluebird Lane",
        "artist-esme-carraway",
        "Esme Carraway",
        2018,
        5,
    ),
    (
        "album-nocturne-engines",
        "Nocturne Engines",
        "artist-glass-horizon",
        "Glass Horizon",
        2025,
        5,
    ),
];

pub fn build_albums() -> Vec<Album> {
    ALBUMS
        .into_iter()
        .map(
            |(id, title, artist_id, artist_name, year, track_count)| Album {
                id: AlbumId::new(id),
                title: title.to_string(),
                artist_id: ArtistId::new(artist_id),
                artist_name: artist_name.to_string(),
                year,
                track_count,
            },
        )
        .collect()
}
