use serde::{Deserialize, Serialize};

use crate::{ArtistId, TrackId};

/// A blocked artist as it is persisted: the id the filter needs plus the name the
/// settings page shows, because nobody can unblock `artist-4821` from a list of ids.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlockedArtist {
    pub id: ArtistId,
    pub name: String,
}

/// A blocked track: its id, its title and whose track it is, so the settings page can
/// say "Sea Fog — Amber Static" rather than an id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlockedTrack {
    pub id: TrackId,
    pub title: String,
    pub artist_name: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blocked_artist_round_trips_through_json() {
        let entry = BlockedArtist {
            id: ArtistId::new("artist-amber-static"),
            name: "Amber Static".to_string(),
        };
        let text = serde_json::to_string(&entry).unwrap();
        assert_eq!(
            text, r#"{"id":"artist-amber-static","name":"Amber Static"}"#,
            "the id is a plain string in the file, not a wrapper object"
        );
        assert_eq!(serde_json::from_str::<BlockedArtist>(&text).unwrap(), entry);
    }

    #[test]
    fn a_blocked_track_round_trips_through_json() {
        let entry = BlockedTrack {
            id: TrackId::new("track-sea-fog"),
            title: "Sea Fog".to_string(),
            artist_name: "Amber Static".to_string(),
        };
        let text = serde_json::to_string(&entry).unwrap();
        assert_eq!(serde_json::from_str::<BlockedTrack>(&text).unwrap(), entry);
    }
}
