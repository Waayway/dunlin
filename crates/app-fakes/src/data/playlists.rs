use app_core::{ImageId, Playlist, PlaylistId, TrackId};

/// (playlist id, name, track ids)
const PLAYLISTS: [(&str, &str, &[&str]); 5] = [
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
    ),
];

pub fn build_playlists() -> Vec<Playlist> {
    PLAYLISTS
        .into_iter()
        .map(|(id, name, track_ids)| Playlist {
            id: PlaylistId::new(id),
            name: name.to_string(),
            track_ids: track_ids.iter().map(|id| TrackId::new(*id)).collect(),
            cover: Some(ImageId::new(format!("{id}-0000-0000-0000-000000000000"))),
            creator: "Fake User".to_string(),
            track_count: track_ids.len() as u32,
            description: None,
        })
        .collect()
}

/// `count` synthetic playlists, each with one (valid) track id borrowed round-robin
/// from the real fixtures — a test-only hook for proving the "Add to playlist" submenu
/// scrolls inside the viewport instead of overflowing it when there are more entries
/// than fit (`DUNLIN_FAKE_MANY_PLAYLISTS`, read once by `FakeLibrary`).
pub fn build_many_playlists(count: usize) -> Vec<Playlist> {
    let track_ids: Vec<&str> = PLAYLISTS
        .iter()
        .flat_map(|(_, _, ids)| ids.iter())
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
                creator: "Fake User".to_string(),
                track_count: 1,
                description: None,
            }
        })
        .collect()
}
