use std::collections::HashSet;

use crate::{Album, Track};

/// The parenthesised markers that distinguish two editions of the same recording. Only
/// these are stripped when titles are compared: "(Live)" or "(Radio Edit)" really are
/// different recordings and must keep their own identity.
const EDITION_MARKERS: [&str; 8] = [
    "explicit",
    "explicit version",
    "explicit content",
    "clean",
    "clean version",
    "edited",
    "edited version",
    "censored",
];

/// Keeps the clean edition when both editions of the same recording are in hand.
///
/// This is a *choice between candidates*, not a lookup: an explicit track is only
/// dropped when a non-explicit track with the same artist and the same base title sits
/// in the same list (a search result, an artist's top tracks, a shelf). A list with no
/// clean counterpart in it comes back unchanged — the setting cannot invent an edition
/// TIDAL did not return.
///
/// Order is preserved for everything that is kept, so the caller's own sort survives.
pub fn prefer_clean_tracks(tracks: Vec<Track>) -> Vec<Track> {
    let clean: HashSet<(String, String)> = tracks
        .iter()
        .filter(|track| !track.explicit)
        .map(track_key)
        .collect();
    tracks
        .into_iter()
        .filter(|track| !track.explicit || !clean.contains(&track_key(track)))
        .collect()
}

/// The album-level twin of [`prefer_clean_tracks`]: an explicit album edition is dropped
/// when the same artist's clean edition of the same album is in the same list.
pub fn prefer_clean_albums(albums: Vec<Album>) -> Vec<Album> {
    let clean: HashSet<(String, String)> = albums
        .iter()
        .filter(|album| !album.explicit)
        .map(album_key)
        .collect();
    albums
        .into_iter()
        .filter(|album| !album.explicit || !clean.contains(&album_key(album)))
        .collect()
}

fn track_key(track: &Track) -> (String, String) {
    (
        base_title(&track.title),
        track.artist_id.as_str().to_string(),
    )
}

fn album_key(album: &Album) -> (String, String) {
    (
        base_title(&album.title),
        album.artist_id.as_str().to_string(),
    )
}

/// A title with its edition marker removed, lowercased, for comparison only:
/// `"Sea Fog (Explicit Version)"` and `"Sea Fog [Clean]"` both become `"sea fog"`.
pub fn base_title(title: &str) -> String {
    let mut text = title.trim();
    // A loop, so "Sea Fog (Clean) (Explicit)" — which TIDAL does occasionally produce
    // for re-releases — reduces all the way down rather than one marker at a time.
    loop {
        let stripped = strip_one_marker(text);
        match stripped {
            Some(shorter) => text = shorter,
            None => break,
        }
    }
    text.to_lowercase()
}

fn strip_one_marker(title: &str) -> Option<&str> {
    let text = title.trim_end();
    for (open, close) in [('(', ')'), ('[', ']')] {
        if let Some(body) = text.strip_suffix(close)
            && let Some(start) = body.rfind(open)
        {
            let inner = body[start + open.len_utf8()..].trim().to_lowercase();
            if EDITION_MARKERS.contains(&inner.as_str()) {
                return Some(text[..start].trim_end());
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_fixtures::{album, track};

    #[test]
    fn edition_markers_are_stripped_and_nothing_else_is() {
        assert_eq!(base_title("Sea Fog"), "sea fog");
        assert_eq!(base_title("Sea Fog (Explicit)"), "sea fog");
        assert_eq!(base_title("Sea Fog [Clean]"), "sea fog");
        assert_eq!(base_title("Sea Fog (Explicit Version) "), "sea fog");
        assert_eq!(base_title("Sea Fog (Clean) (Explicit)"), "sea fog");
        assert_eq!(
            base_title("Sea Fog (Live)"),
            "sea fog (live)",
            "a live take is a different recording, not an edition"
        );
        assert_eq!(base_title("Sea Fog (Radio Edit)"), "sea fog (radio edit)");
    }

    #[test]
    fn the_explicit_twin_is_dropped_when_a_clean_one_is_present() {
        let tracks = vec![
            track("t-explicit", "Sea Fog (Explicit)", "a1", true),
            track("t-clean", "Sea Fog", "a1", false),
            track("t-other", "Harbor Lights", "a1", true),
        ];
        let kept = prefer_clean_tracks(tracks);
        let ids: Vec<_> = kept.iter().map(|t| t.id.as_str().to_string()).collect();
        assert_eq!(
            ids,
            vec!["t-clean", "t-other"],
            "only the explicit track that has a clean twin goes"
        );
    }

    #[test]
    fn a_list_with_no_clean_twin_is_unchanged() {
        let tracks = vec![
            track("t-explicit", "Sea Fog", "a1", true),
            track("t-other", "Harbor Lights", "a1", false),
        ];
        let kept = prefer_clean_tracks(tracks.clone());
        assert_eq!(kept, tracks);
    }

    #[test]
    fn the_same_title_by_another_artist_is_not_a_twin() {
        let tracks = vec![
            track("t-explicit", "Sea Fog", "a1", true),
            track("t-clean", "Sea Fog", "a2", false),
        ];
        assert_eq!(prefer_clean_tracks(tracks.clone()), tracks);
    }

    #[test]
    fn the_kept_tracks_stay_in_the_callers_order() {
        let tracks = vec![
            track("t-clean", "Sea Fog", "a1", false),
            track("t-second", "Harbor Lights", "a1", false),
            track("t-explicit", "Sea Fog (Explicit)", "a1", true),
            track("t-third", "Drift Home", "a1", false),
        ];
        let kept = prefer_clean_tracks(tracks);
        let ids: Vec<_> = kept.iter().map(|t| t.id.as_str().to_string()).collect();
        assert_eq!(ids, vec!["t-clean", "t-second", "t-third"]);
    }

    #[test]
    fn albums_pick_the_clean_edition_too() {
        let albums = vec![
            album("al-explicit", "Tide Lines (Explicit)", "a1", true),
            album("al-clean", "Tide Lines", "a1", false),
            album("al-live", "Tide Lines (Live)", "a1", true),
        ];
        let kept = prefer_clean_albums(albums);
        let ids: Vec<_> = kept.iter().map(|a| a.id.as_str().to_string()).collect();
        assert_eq!(ids, vec!["al-clean", "al-live"]);
    }
}
