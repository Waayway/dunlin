use app_core::{ImageId, Playlist, PlaylistId, Track};
use tidlers::client::models::collection::playlist::CollectionPlaylistEntry;
use tidlers::client::models::playlist::{PlaylistItem, PlaylistMedia, PlaylistResponse};

use super::track::map_track;

/// `get_playlist`/`list_playlists` only return the creator's numeric id, never a
/// display name, so the best we can show without a separate user lookup is this.
pub fn map_playlist(playlist: &PlaylistResponse) -> Playlist {
    Playlist {
        id: PlaylistId::new(playlist.uuid.clone()),
        name: playlist.title.clone(),
        track_ids: Vec::new(),
        cover: Some(ImageId::new(playlist.image.clone())),
        creator: format!("user {}", playlist.creator.id),
        track_count: playlist.number_of_tracks as u32,
        description: (!playlist.description.is_empty()).then(|| playlist.description.clone()),
    }
}

/// Maps what `create_playlist` hands back. The create response carries the creator's
/// display name when TIDAL knows one, unlike `get_playlist`, and a freshly created
/// playlist has no cover image yet (`image` is an empty string, not `null`).
pub fn map_created_playlist(entry: &CollectionPlaylistEntry) -> Playlist {
    let data = &entry.data;
    Playlist {
        id: PlaylistId::new(data.uuid.clone()),
        name: data.title.clone(),
        track_ids: Vec::new(),
        cover: (!data.image.is_empty()).then(|| ImageId::new(data.image.clone())),
        creator: data
            .creator
            .name
            .clone()
            .unwrap_or_else(|| format!("user {}", data.creator.id)),
        track_count: data.number_of_tracks.max(0) as u32,
        description: (!data.description.is_empty()).then(|| data.description.clone()),
    }
}

/// Maps a page of playlist items to tracks, skipping videos (not modeled yet).
pub fn map_playlist_items(items: &[PlaylistItem]) -> Vec<Track> {
    items
        .iter()
        .filter_map(|entry| match &entry.item {
            PlaylistMedia::Track(track) => Some(map_track(track)),
            PlaylistMedia::Video(_) => {
                tracing::debug!("skipping playlist video item: videos are not modeled yet");
                None
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLAYLIST_RESPONSE: &str = r#"{
        "uuid": "11111111-2222-3333-4444-555555555555",
        "title": "Late Shift Mix",
        "numberOfTracks": 6,
        "numberOfVideos": 0,
        "creator": {"id": 42},
        "description": "",
        "duration": 1234,
        "lastUpdated": "2026-01-01T00:00:00.000+0000",
        "created": "2025-01-01T00:00:00.000+0000",
        "type": "USER",
        "publicPlaylist": false,
        "url": "https://tidal.com/playlist/11111111-2222-3333-4444-555555555555",
        "image": "cover-uuid",
        "popularity": 0,
        "squareImage": "square-uuid",
        "customImageUrl": null,
        "promotedArtists": [],
        "lastItemAddedAt": null
    }"#;

    #[test]
    fn empty_description_maps_to_none() {
        let playlist: PlaylistResponse = serde_json::from_str(PLAYLIST_RESPONSE).unwrap();
        let mapped = map_playlist(&playlist);

        assert_eq!(
            mapped.id,
            PlaylistId::new("11111111-2222-3333-4444-555555555555")
        );
        assert_eq!(mapped.name, "Late Shift Mix");
        assert_eq!(mapped.creator, "user 42");
        assert_eq!(mapped.track_count, 6);
        assert_eq!(mapped.cover.unwrap().as_str(), "cover-uuid");
        assert_eq!(mapped.description, None);
    }

    #[test]
    fn non_empty_description_is_kept() {
        let mut value: serde_json::Value = serde_json::from_str(PLAYLIST_RESPONSE).unwrap();
        value["description"] = serde_json::json!("A late-night mix.");
        let playlist: PlaylistResponse = serde_json::from_value(value).unwrap();
        let mapped = map_playlist(&playlist);

        assert_eq!(mapped.description, Some("A late-night mix.".to_string()));
    }

    const TRACK_ITEM: &str = r#"{
        "item": {
            "id": 1, "title": "A Track", "duration": 100, "replayGain": 0.0, "peak": 0.0,
            "allowStreaming": true, "streamReady": true, "payToStream": false,
            "adSupportedStreamReady": true, "djReady": false, "stemReady": false,
            "streamStartDate": null, "premiumStreamingOnly": false, "trackNumber": 1,
            "volumeNumber": 1, "version": null, "popularity": 0, "copyright": null,
            "bpm": null, "key": null, "keyScale": null, "url": "http://t/1", "isrc": null,
            "editable": false, "explicit": false, "audioQuality": "LOSSLESS",
            "audioModes": ["STEREO"], "mediaMetadata": null, "upload": false,
            "accessType": "PUBLIC", "spotlighted": false, "dateAdded": null, "index": 1,
            "artist": {"id": 1, "name": "Artist", "handle": null, "picture": null},
            "artists": [{"id": 1, "name": "Artist", "handle": null, "picture": null}],
            "album": null, "mixes": null, "itemUuid": null
        },
        "type": "track",
        "cut": null
    }"#;

    const VIDEO_ITEM: &str = r#"{
        "item": {
            "id": 2, "title": "A Video", "volumeNumber": 0, "trackNumber": 0,
            "releaseDate": "2022-09-01T00:00:00.000+0000", "imagePath": null,
            "imageId": null, "vibrantColor": null, "duration": 60, "quality": "MP4_1080P",
            "streamReady": true, "adSupportedStreamReady": true, "djReady": false,
            "stemReady": false, "streamStartDate": null, "allowStreaming": true,
            "explicit": false, "popularity": 0, "type": "Music Video", "adsUrl": null,
            "adsPrePaywallOnly": true,
            "artist": {"id": 1, "name": "Artist", "handle": null, "picture": null},
            "artists": [{"id": 1, "name": "Artist", "handle": null, "picture": null}],
            "album": null, "dateAdded": null, "index": 2, "itemUuid": null
        },
        "type": "video",
        "cut": null
    }"#;

    const CREATED_ENTRY: &str = r#"{
        "trn": "trn:playlist:aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee",
        "itemType": "PLAYLIST",
        "addedAt": "2026-11-28T10:00:00.000+0000",
        "lastModifiedAt": "2026-11-28T10:00:00.000+0000",
        "name": "Night Drive",
        "parent": null,
        "data": {
            "uuid": "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee",
            "type": "EDITORIAL",
            "creator": {"id": 42, "name": "Thijs", "picture": null, "type": "USER"},
            "curators": [],
            "contentBehavior": "UNRESTRICTED",
            "sharingLevel": "PRIVATE",
            "status": "READY",
            "source": "USER",
            "title": "Night Drive",
            "description": "",
            "image": "",
            "squareImage": "",
            "customImageUrl": null,
            "url": "https://tidal.com/playlist/aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee",
            "created": "2026-11-28T10:00:00.000+0000",
            "lastUpdated": "2026-11-28T10:00:00.000+0000",
            "lastItemAddedAt": null,
            "duration": 0,
            "numberOfTracks": 0,
            "numberOfVideos": 0,
            "promotedArtists": [],
            "trn": "trn:playlist:aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee",
            "itemType": "PLAYLIST"
        }
    }"#;

    #[test]
    fn a_created_playlist_maps_to_an_empty_coverless_playlist() {
        let entry: CollectionPlaylistEntry = serde_json::from_str(CREATED_ENTRY).unwrap();
        let mapped = map_created_playlist(&entry);

        assert_eq!(
            mapped.id,
            PlaylistId::new("aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee")
        );
        assert_eq!(mapped.name, "Night Drive");
        assert_eq!(mapped.creator, "Thijs");
        assert_eq!(mapped.track_count, 0);
        assert_eq!(mapped.description, None);
        assert_eq!(
            mapped.cover, None,
            "an empty image id must not become a cover that cannot load"
        );
    }

    #[test]
    fn a_created_playlist_without_a_creator_name_falls_back_to_the_user_id() {
        let mut value: serde_json::Value = serde_json::from_str(CREATED_ENTRY).unwrap();
        value["data"]["creator"]["name"] = serde_json::Value::Null;
        value["data"]["image"] = serde_json::json!("cover-uuid");
        value["data"]["description"] = serde_json::json!("Late night only.");
        let entry: CollectionPlaylistEntry = serde_json::from_value(value).unwrap();
        let mapped = map_created_playlist(&entry);

        assert_eq!(mapped.creator, "user 42");
        assert_eq!(mapped.cover.unwrap().as_str(), "cover-uuid");
        assert_eq!(mapped.description, Some("Late night only.".to_string()));
    }

    #[test]
    fn video_items_are_skipped_tracks_are_kept() {
        let items: Vec<PlaylistItem> = serde_json::from_value(serde_json::json!([
            serde_json::from_str::<serde_json::Value>(TRACK_ITEM).unwrap(),
            serde_json::from_str::<serde_json::Value>(VIDEO_ITEM).unwrap(),
        ]))
        .unwrap();
        let tracks = map_playlist_items(&items);

        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].title, "A Track");
    }
}
