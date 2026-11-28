use serde::{Deserialize, Serialize};

use crate::scrobble::{Listen, ListenInfo};

/// The body of `POST /1/submit-listens`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubmitListens {
    pub listen_type: String,
    pub payload: Vec<Payload>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Payload {
    /// Absent for `playing_now`, required for `single`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub listened_at: Option<u64>,
    pub track_metadata: TrackMetadata,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackMetadata {
    pub artist_name: String,
    pub track_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub release_name: Option<String>,
    pub additional_info: AdditionalInfo,
}

/// The documented optional fields. `music_service_name` and `submission_client` are what
/// ListenBrainz asks clients to send so a user can tell where a listen came from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdditionalInfo {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tracknumber: Option<u32>,
    pub media_player: String,
    pub submission_client: String,
    pub music_service_name: String,
    /// The TIDAL track id, so a listen can be traced back.
    pub music_service_id: String,
}

const CLIENT_NAME: &str = "Dunlin";
const SERVICE_NAME: &str = "TIDAL";

fn metadata(info: &ListenInfo) -> TrackMetadata {
    TrackMetadata {
        artist_name: info.artist.clone(),
        track_name: info.title.clone(),
        release_name: (!info.album.is_empty()).then(|| info.album.clone()),
        additional_info: AdditionalInfo {
            duration_ms: (info.duration_secs > 0).then(|| info.duration_secs * 1_000),
            tracknumber: (info.track_number > 0).then_some(info.track_number),
            media_player: CLIENT_NAME.to_string(),
            submission_client: CLIENT_NAME.to_string(),
            music_service_name: SERVICE_NAME.to_string(),
            music_service_id: info.track_id.clone(),
        },
    }
}

/// `listen_type: "playing_now"`, which carries no timestamp.
pub fn now_playing_body(info: &ListenInfo) -> SubmitListens {
    SubmitListens {
        listen_type: "playing_now".to_string(),
        payload: vec![Payload {
            listened_at: None,
            track_metadata: metadata(info),
        }],
    }
}

/// `listen_type: "single"`, one payload per listen, each with the time playback started.
pub fn single_listens_body(listens: &[Listen]) -> SubmitListens {
    SubmitListens {
        listen_type: "single".to_string(),
        payload: listens
            .iter()
            .map(|listen| Payload {
                listened_at: Some(listen.started_at),
                track_metadata: metadata(&listen.info),
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info() -> ListenInfo {
        ListenInfo::from_track(&app_fakes::build_tracks().swap_remove(0))
    }

    #[test]
    fn a_now_playing_body_has_no_timestamp() {
        let body = now_playing_body(&info());
        assert_eq!(body.listen_type, "playing_now");
        assert_eq!(body.payload.len(), 1);
        assert_eq!(body.payload[0].listened_at, None);
        let text = serde_json::to_string(&body).unwrap();
        assert!(!text.contains("listened_at"), "{text}");
    }

    #[test]
    fn a_single_body_carries_the_start_of_playback() {
        let body = single_listens_body(&[Listen::new(info(), 1_700_000_000)]);
        assert_eq!(body.listen_type, "single");
        assert_eq!(body.payload[0].listened_at, Some(1_700_000_000));
    }

    #[test]
    fn metadata_maps_the_documented_fields() {
        let info = info();
        let body = now_playing_body(&info);
        let metadata = &body.payload[0].track_metadata;
        assert_eq!(metadata.artist_name, info.artist);
        assert_eq!(metadata.track_name, info.title);
        assert_eq!(metadata.release_name.as_deref(), Some(info.album.as_str()));
        assert_eq!(
            metadata.additional_info.duration_ms,
            Some(info.duration_secs * 1_000)
        );
        assert_eq!(metadata.additional_info.music_service_id, info.track_id);
        assert_eq!(metadata.additional_info.music_service_name, "TIDAL");
        assert_eq!(metadata.additional_info.submission_client, "Dunlin");
    }

    #[test]
    fn empty_and_zero_fields_are_left_out() {
        let mut info = info();
        info.album = String::new();
        info.duration_secs = 0;
        info.track_number = 0;
        let body = now_playing_body(&info);
        let text = serde_json::to_string(&body).unwrap();
        assert!(!text.contains("release_name"), "{text}");
        assert!(!text.contains("duration_ms"), "{text}");
        assert!(!text.contains("tracknumber"), "{text}");
    }

    #[test]
    fn a_batch_keeps_every_listen_in_order() {
        let body = single_listens_body(&[
            Listen::new(info(), 10),
            Listen::new(info(), 20),
            Listen::new(info(), 30),
        ]);
        assert_eq!(
            body.payload
                .iter()
                .map(|payload| payload.listened_at)
                .collect::<Vec<_>>(),
            vec![Some(10), Some(20), Some(30)]
        );
    }
}
