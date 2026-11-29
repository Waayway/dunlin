use app_core::{AlbumId, ArtistId, ImageId, Quality, Track, TrackDuration, TrackId};

struct AlbumTracks {
    album_id: &'static str,
    album_title: &'static str,
    artist_id: &'static str,
    artist_name: &'static str,
    quality: Quality,
    explicit: bool,
    ai: bool,
    tracks: [(&'static str, &'static str, u32, u64); 5],
}

const ALBUM_TRACKS: [AlbumTracks; 8] = [
    AlbumTracks {
        album_id: "album-amber-static",
        album_title: "Amber Static",
        artist_id: "artist-nova-fenwick",
        artist_name: "Nova Fenwick",
        quality: Quality::Lossless,
        explicit: false,
        ai: false,
        tracks: [
            ("track-amber-static-01", "Static Bloom", 1, 198),
            ("track-amber-static-02", "Halflight", 2, 221),
            ("track-amber-static-03", "Amber Static", 3, 254),
            ("track-amber-static-04", "Copper Wire", 4, 187),
            ("track-amber-static-05", "Afterglow Drift", 5, 301),
        ],
    },
    AlbumTracks {
        album_id: "album-low-tide-radio",
        album_title: "Low Tide Radio",
        artist_id: "artist-nova-fenwick",
        artist_name: "Nova Fenwick",
        quality: Quality::Lossless,
        explicit: false,
        ai: false,
        tracks: [
            ("track-low-tide-radio-01", "Low Tide", 1, 210),
            ("track-low-tide-radio-02", "Radio Silence", 2, 245),
            ("track-low-tide-radio-03", "Salt Years", 3, 198),
            ("track-low-tide-radio-04", "Harbor Lights", 4, 233),
            ("track-low-tide-radio-05", "Drift Home", 5, 276),
        ],
    },
    AlbumTracks {
        album_id: "album-paper-weather",
        album_title: "Paper Weather",
        artist_id: "artist-marigold-sirens",
        artist_name: "The Marigold Sirens",
        quality: Quality::Normal,
        explicit: false,
        ai: false,
        tracks: [
            ("track-paper-weather-01", "Paper Weather", 1, 189),
            ("track-paper-weather-02", "Thin Ice", 2, 204),
            ("track-paper-weather-03", "Siren Call", 3, 256),
            ("track-paper-weather-04", "Weathered Hands", 4, 221),
            ("track-paper-weather-05", "Last Page", 5, 198),
        ],
    },
    AlbumTracks {
        album_id: "album-sundown-freight",
        album_title: "Sundown Freight",
        artist_id: "artist-dustbowl-radio",
        artist_name: "Dustbowl Radio",
        quality: Quality::High,
        explicit: false,
        ai: false,
        tracks: [
            ("track-sundown-freight-01", "Sundown Freight", 1, 212),
            ("track-sundown-freight-02", "Boxcar Blues", 2, 198),
            ("track-sundown-freight-03", "Rust Belt Prayer", 3, 267),
            ("track-sundown-freight-04", "Gravel Road", 4, 189),
            ("track-sundown-freight-05", "Freight Line", 5, 234),
        ],
    },
    AlbumTracks {
        album_id: "album-gravel-hymn",
        album_title: "Gravel Hymn",
        artist_id: "artist-dustbowl-radio",
        artist_name: "Dustbowl Radio",
        quality: Quality::HiRes,
        explicit: true,
        ai: false,
        tracks: [
            ("track-gravel-hymn-01", "Gravel Hymn", 1, 223),
            ("track-gravel-hymn-02", "Dust and Bone", 2, 201),
            ("track-gravel-hymn-03", "Windbreak", 3, 178),
            ("track-gravel-hymn-04", "Hollow Creek", 4, 245),
            ("track-gravel-hymn-05", "Fieldsong", 5, 267),
        ],
    },
    AlbumTracks {
        album_id: "album-analog-ghosts",
        album_title: "Analog Ghosts",
        artist_id: "artist-kilo-static",
        artist_name: "Kilo Static",
        quality: Quality::Lossless,
        explicit: false,
        // The one fixture album flagged AI-generated, so fake mode always has one to
        // screenshot without hand-editing the fixtures each time.
        ai: true,
        tracks: [
            ("track-analog-ghosts-01", "Analog Ghosts", 1, 198),
            ("track-analog-ghosts-02", "Static Pulse", 2, 212),
            ("track-analog-ghosts-03", "Tape Hiss", 3, 165),
            // Deliberately long: proves the title truncates before the trailing badges
            // (AI/explicit/duration/quality/menu) ever get pushed off the row.
            (
                "track-analog-ghosts-04",
                "Frequency Drift (Extended Late-Night Radio Edit for the Longest Possible Playlist Row Title Imaginable)",
                4,
                289,
            ),
            ("track-analog-ghosts-05", "Signal Lost", 5, 223),
        ],
    },
    AlbumTracks {
        album_id: "album-bluebird-lane",
        album_title: "Bluebird Lane",
        artist_id: "artist-esme-carraway",
        artist_name: "Esme Carraway",
        quality: Quality::Normal,
        explicit: false,
        ai: false,
        tracks: [
            ("track-bluebird-lane-01", "Bluebird Lane", 1, 187),
            ("track-bluebird-lane-02", "Porch Light", 2, 201),
            ("track-bluebird-lane-03", "Sunday Slow", 3, 234),
            ("track-bluebird-lane-04", "Wildflower Season", 4, 212),
            ("track-bluebird-lane-05", "Evening Hymn", 5, 256),
        ],
    },
    AlbumTracks {
        album_id: "album-nocturne-engines",
        album_title: "Nocturne Engines",
        artist_id: "artist-glass-horizon",
        artist_name: "Glass Horizon",
        quality: Quality::HiRes,
        explicit: false,
        ai: false,
        tracks: [
            ("track-nocturne-engines-01", "Nocturne Engines", 1, 245),
            ("track-nocturne-engines-02", "Glasswork", 2, 198),
            ("track-nocturne-engines-03", "Midnight Vector", 3, 267),
            ("track-nocturne-engines-04", "Horizon Drift", 4, 223),
            ("track-nocturne-engines-05", "Last Transmission", 5, 312),
        ],
    },
];

pub fn build_tracks() -> Vec<Track> {
    ALBUM_TRACKS
        .iter()
        .flat_map(|album| {
            album
                .tracks
                .iter()
                .map(move |(id, title, number, secs)| Track {
                    id: TrackId::new(*id),
                    title: title.to_string(),
                    artist_id: ArtistId::new(album.artist_id),
                    artist_name: album.artist_name.to_string(),
                    album_id: AlbumId::new(album.album_id),
                    album_title: album.album_title.to_string(),
                    track_number: *number,
                    // Every fixture album is single-disc.
                    disc_number: 1,
                    duration: TrackDuration::from_secs(*secs),
                    quality: album.quality,
                    explicit: album.explicit,
                    ai: album.ai,
                    cover: Some(ImageId::new(format!(
                        "{}-0000-0000-0000-000000000000",
                        album.album_id
                    ))),
                })
        })
        .collect()
}

/// Every fixture track's id, in `build_tracks()`'s order — lets `build_long_playlist`
/// build a synthetic long list that still resolves to real tracks.
pub(crate) fn fixture_track_ids() -> Vec<&'static str> {
    ALBUM_TRACKS
        .iter()
        .flat_map(|album| album.tracks.iter().map(|(id, ..)| *id))
        .collect()
}
