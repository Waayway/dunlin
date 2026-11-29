use std::sync::atomic::{AtomicUsize, Ordering};

use app_core::{ImageId, ImageSource, Playlist, PlaylistId, TrackId};

/// Whether a fixture playlist carries its own cover, a custom image URL, or neither
/// (the "typical user-made playlist" case `playlist_cover` builds a mosaic for).
enum Cover {
    Tidal,
    Url,
    None,
}

/// (playlist id, name, track ids, cover)
const PLAYLISTS: [(&str, &str, &[&str], Cover); 8] = [
    (
        "playlist-late-shift-mix",
        "Late Shift Mix",
        &[
            "track-amber-static-01",
            "track-low-tide-radio-02",
            "track-analog-ghosts-03",
            "track-nocturne-engines-01",
            "track-gravel-hymn-02",
            "track-bluebird-lane-04",
        ],
        Cover::Tidal,
    ),
    (
        "playlist-sunday-reset",
        "Sunday Reset",
        &[
            "track-bluebird-lane-01",
            "track-paper-weather-05",
            "track-low-tide-radio-05",
            "track-sundown-freight-04",
            "track-amber-static-04",
        ],
        // Demonstrates `customImageUrl`: a complete URL, not a TIDAL uuid.
        Cover::Url,
    ),
    (
        "playlist-commute-static",
        "Commute Static",
        &[
            "track-sundown-freight-01",
            "track-analog-ghosts-02",
            "track-gravel-hymn-01",
            "track-paper-weather-02",
            "track-nocturne-engines-03",
            "track-low-tide-radio-01",
            "track-amber-static-03",
        ],
        // No playlist-level cover: `playlist_cover` builds a 2x2 mosaic from this
        // playlist's first four distinct track covers (7 distinct albums here).
        Cover::None,
    ),
    (
        "playlist-deep-focus",
        "Deep Focus",
        &[
            "track-nocturne-engines-04",
            "track-amber-static-05",
            "track-gravel-hymn-04",
            "track-analog-ghosts-04",
            "track-low-tide-radio-04",
            "track-bluebird-lane-03",
            "track-paper-weather-03",
            "track-sundown-freight-03",
        ],
        Cover::Tidal,
    ),
    (
        "playlist-clair-obscur",
        // A real example the owner hit: long enough to overflow a 220px sidebar
        // unless the row truncates it — see `components/sidebar.rs`.
        "Clair obscur : Expedition 33 a painted Symphony",
        &[
            "track-amber-static-02",
            "track-low-tide-radio-03",
            "track-paper-weather-04",
        ],
        Cover::Tidal,
    ),
    (
        "playlist-empty",
        "Empty Playlist",
        // No tracks and no cover: `playlist_cover` has nothing to build a mosaic
        // from, so it falls back to the neutral note-glyph placeholder.
        &[],
        Cover::None,
    ),
    (
        // The id becomes part of the generated cover's uuid below, and
        // `app_fakes::image_loader::GeneratedFetch` recognizes the substring
        // "brokencover" in the resulting URL to simulate a real fetch failure (what a
        // 404 for a playlist image size TIDAL does not serve looks like) without any
        // network access — reproducing the blank-sidebar-cover bug on purpose.
        "playlist-brokencover",
        "Broken Cover (404)",
        &["track-amber-static-01"],
        Cover::Tidal,
    ),
    (
        // Same mechanism, but the simulated fetch "succeeds" with zero bytes — what a
        // stale, pre-fix cache entry (a cached 404 error body, misnamed `.jpg`) looks
        // like to gpui's `img()`: a file exists, but it does not decode.
        "playlist-emptyimage",
        "Empty Image",
        &["track-amber-static-01"],
        Cover::Tidal,
    ),
];

pub fn build_playlists() -> Vec<Playlist> {
    let mut playlists: Vec<Playlist> = PLAYLISTS
        .iter()
        .map(|(id, name, track_ids, cover)| Playlist {
            id: PlaylistId::new(*id),
            name: name.to_string(),
            track_ids: track_ids.iter().map(|id| TrackId::new(*id)).collect(),
            cover: match cover {
                Cover::Tidal => Some(ImageSource::Tidal(ImageId::new(format!(
                    "{id}-0000-0000-0000-000000000000"
                )))),
                Cover::Url => Some(ImageSource::Url(format!(
                    "https://resources.tidal.com/images/{id}-custom/750x750.jpg"
                ))),
                Cover::None => None,
            },
            creator: Some("Fake User".to_string()),
            track_count: track_ids.len() as u32,
            description: None,
        })
        .collect();
    playlists.push(build_long_playlist());
    playlists
}

/// Default length of the "Current obsessions" fixture playlist: long enough to show
/// both 2- and 3-digit row positions (the owner's real playlist had 103 tracks).
const DEFAULT_LONG_PLAYLIST_TRACK_COUNT: usize = 103;

/// Overridden by `set_long_playlist_track_count` (`dunlin --fake-tracks N`), for
/// measuring scrollbar/virtual-list performance at a chosen row count.
static LONG_PLAYLIST_TRACK_COUNT: AtomicUsize = AtomicUsize::new(DEFAULT_LONG_PLAYLIST_TRACK_COUNT);

/// Resizes the "Current obsessions" fixture playlist for the rest of the process —
/// `dunlin --fake-tracks N` calls this once, before the fake services are built, so a
/// screenshot or measurement run can ask for a 100/500/2000-track playlist without a
/// real TIDAL account. Not a `Services`/`Sim` field: like `DUNLIN_FAKE_MANY_PLAYLISTS`,
/// this is a test/screenshot-only knob, not something the real app ever varies.
pub fn set_long_playlist_track_count(count: usize) {
    LONG_PLAYLIST_TRACK_COUNT.store(count, Ordering::Relaxed);
}

/// Cycles through the 40 fixture tracks so every id still resolves to a real track,
/// however long the playlist is asked to be.
fn build_long_playlist() -> Playlist {
    let track_count = LONG_PLAYLIST_TRACK_COUNT.load(Ordering::Relaxed);
    let base_ids: Vec<&str> = super::tracks::fixture_track_ids();
    let track_ids: Vec<TrackId> = (0..track_count)
        .map(|i| TrackId::new(base_ids[i % base_ids.len()]))
        .collect();
    Playlist {
        id: PlaylistId::new("playlist-current-obsessions"),
        name: "Current obsessions".to_string(),
        track_ids,
        cover: Some(ImageSource::Tidal(ImageId::new(
            "playlist-current-obsessions-0000-0000-0000-000000000000",
        ))),
        creator: Some("Fake User".to_string()),
        track_count: track_count as u32,
        description: None,
    }
}

/// `count` synthetic playlists, each with one (valid) track id borrowed round-robin
/// from the real fixtures — a test-only hook for proving the "Add to playlist" submenu
/// scrolls inside the viewport instead of overflowing it when there are more entries
/// than fit (`DUNLIN_FAKE_MANY_PLAYLISTS`, read once by `FakeLibrary`).
pub fn build_many_playlists(count: usize) -> Vec<Playlist> {
    let track_ids: Vec<&str> = PLAYLISTS
        .iter()
        .flat_map(|(_, _, ids, _)| ids.iter())
        .copied()
        .collect();
    (0..count)
        .map(|i| {
            let track_id = track_ids[i % track_ids.len()];
            Playlist {
                id: PlaylistId::new(format!("playlist-many-{i}")),
                name: format!("Generated Playlist {i}"),
                track_ids: vec![TrackId::new(track_id)],
                cover: None,
                creator: Some("Fake User".to_string()),
                track_count: 1,
                description: None,
            }
        })
        .collect()
}
