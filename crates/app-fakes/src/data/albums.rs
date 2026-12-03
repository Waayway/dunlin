use app_core::{Album, AlbumId, ArtistId, ImageId, Quality};

struct AlbumFixture {
    id: &'static str,
    title: &'static str,
    artist_id: &'static str,
    artist_name: &'static str,
    release_year: u16,
    track_count: u32,
    quality: Quality,
    explicit: bool,
    ai: bool,
}

const ALBUMS: [AlbumFixture; 9] = [
    AlbumFixture {
        id: "album-amber-static",
        title: "Amber Static",
        artist_id: "artist-nova-fenwick",
        artist_name: "Nova Fenwick",
        release_year: 2021,
        track_count: 5,
        quality: Quality::Lossless,
        explicit: false,
        ai: false,
    },
    AlbumFixture {
        id: "album-low-tide-radio",
        title: "Low Tide Radio",
        artist_id: "artist-nova-fenwick",
        artist_name: "Nova Fenwick",
        release_year: 2023,
        track_count: 5,
        quality: Quality::Lossless,
        explicit: false,
        ai: false,
    },
    AlbumFixture {
        id: "album-paper-weather",
        title: "Paper Weather",
        artist_id: "artist-marigold-sirens",
        artist_name: "The Marigold Sirens",
        release_year: 2019,
        track_count: 5,
        quality: Quality::Normal,
        explicit: false,
        ai: false,
    },
    AlbumFixture {
        id: "album-sundown-freight",
        title: "Sundown Freight",
        artist_id: "artist-dustbowl-radio",
        artist_name: "Dustbowl Radio",
        release_year: 2022,
        track_count: 5,
        quality: Quality::High,
        explicit: false,
        ai: false,
    },
    AlbumFixture {
        id: "album-gravel-hymn",
        title: "Gravel Hymn",
        artist_id: "artist-dustbowl-radio",
        artist_name: "Dustbowl Radio",
        release_year: 2024,
        track_count: 5,
        quality: Quality::HiRes,
        explicit: true,
        ai: false,
    },
    AlbumFixture {
        id: "album-analog-ghosts",
        title: "Analog Ghosts",
        artist_id: "artist-kilo-static",
        artist_name: "Kilo Static",
        release_year: 2020,
        track_count: 5,
        quality: Quality::Lossless,
        explicit: false,
        // The one fixture album flagged AI-generated, so fake mode always has one to
        // screenshot without hand-editing the fixtures each time.
        ai: true,
    },
    AlbumFixture {
        id: "album-bluebird-lane",
        title: "Bluebird Lane",
        artist_id: "artist-esme-carraway",
        artist_name: "Esme Carraway",
        release_year: 2018,
        track_count: 5,
        quality: Quality::Normal,
        explicit: false,
        ai: false,
    },
    AlbumFixture {
        id: "album-nocturne-engines",
        title: "Nocturne Engines",
        artist_id: "artist-glass-horizon",
        artist_name: "Glass Horizon",
        release_year: 2025,
        track_count: 5,
        quality: Quality::HiRes,
        explicit: false,
        ai: false,
    },
    AlbumFixture {
        id: "album-world-mix",
        // Not a real-world title, but every track title on it is a real phrase in its
        // script (see `tracks.rs`) — `--fake-open-mixed-script`'s one fixture for the
        // "a title can be in any script" screenshot (Latin, Cyrillic, Greek,
        // Vietnamese, Japanese, Arabic).
        title: "World Mix",
        artist_id: "artist-polyglot-radio",
        artist_name: "Polyglot Radio",
        release_year: 2026,
        track_count: 6,
        quality: Quality::Lossless,
        explicit: false,
        ai: false,
    },
];

pub fn build_albums() -> Vec<Album> {
    ALBUMS
        .iter()
        .map(|album| Album {
            id: AlbumId::new(album.id),
            title: album.title.to_string(),
            artist_id: ArtistId::new(album.artist_id),
            artist_name: album.artist_name.to_string(),
            release_year: Some(album.release_year),
            track_count: album.track_count,
            cover: Some(ImageId::new(format!(
                "{}-0000-0000-0000-000000000000",
                album.id
            ))),
            explicit: album.explicit,
            ai: album.ai,
            quality: album.quality,
        })
        .collect()
}
