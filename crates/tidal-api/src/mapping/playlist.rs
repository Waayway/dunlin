use app_core::{ImageId, ImageSource, Playlist, PlaylistId, Track};
use tidlers::client::models::collection::playlist::CollectionPlaylistEntry;
use tidlers::client::models::playlist::{PlaylistItem, PlaylistMedia, PlaylistResponse};

use super::track::map_track;

/// Picks a playlist's cover from TIDAL's three (possibly-empty) image fields:
/// `customImageUrl` (a complete URL) first, then `squareImage` (a square crop, so
/// preferred over the non-square `image`), then `image`, then nothing — `map_playlist`
/// used to build `ImageId::new(playlist.image)` even when `image` was `""`, which
/// produced a URL that could never load.
pub fn resolve_playlist_image(
    image: &str,
    square_image: &str,
    custom_image_url: Option<&str>,
) -> Option<ImageSource> {
    if let Some(url) = custom_image_url.filter(|url| !url.is_empty()) {
        return Some(ImageSource::Url(url.to_string()));
    }
    if !square_image.is_empty() {
        return Some(ImageSource::Tidal(ImageId::new(square_image)));
    }
    if !image.is_empty() {
        return Some(ImageSource::Tidal(ImageId::new(image)));
    }
    None
}

/// `get_playlist`/`list_playlists` only return the creator's numeric id, never a
/// display name; `creator` is left `None` here and resolved by the caller (`TidalCatalog`,
/// which can see the session's own user and look up anyone else's name) — this function
/// never fabricates a "user <id>" string.
pub fn map_playlist(playlist: &PlaylistResponse) -> Playlist {
    Playlist {
        id: PlaylistId::new(playlist.uuid.clone()),
        name: playlist.title.clone(),
        track_ids: Vec::new(),
        cover: resolve_playlist_image(
            &playlist.image,
            &playlist.square_image,
            playlist.custom_image_url.as_deref(),
        ),
        creator: None,
        track_count: playlist.number_of_tracks as u32,
        description: (!playlist.description.is_empty()).then(|| playlist.description.clone()),
    }
}

/// Maps what `create_playlist` hands back. The create response carries the creator's
/// display name when TIDAL knows one, unlike `get_playlist` — never a raw id otherwise.
pub fn map_created_playlist(entry: &CollectionPlaylistEntry) -> Playlist {
    let data = &entry.data;
    Playlist {
        id: PlaylistId::new(data.uuid.clone()),
        name: data.title.clone(),
        track_ids: Vec::new(),
        cover: resolve_playlist_image(
            &data.image,
            &data.square_image,
            data.custom_image_url.as_deref(),
        ),
        creator: data.creator.name.clone(),
        track_count: data.number_of_tracks.max(0) as u32,
        description: (!data.description.is_empty()).then(|| data.description.clone()),
    }
}

/// A stable identity for a playlist item across pages. A track and a video can share
/// the same numeric id, so which kind an entry is is part of the key.
pub fn playlist_item_key(entry: &PlaylistItem) -> (bool, u64) {
    match &entry.item {
        PlaylistMedia::Track(track) => (false, track.id),
        PlaylistMedia::Video(video) => (true, video.id),
    }
}

/// Maps one playlist entry to a track, skipping videos (not modeled yet).
pub fn map_playlist_item(entry: &PlaylistItem) -> Option<Track> {
    match &entry.item {
        PlaylistMedia::Track(track) => Some(map_track(track)),
        PlaylistMedia::Video(_) => {
            tracing::debug!("skipping playlist video item: videos are not modeled yet");
            None
        }
    }
}

/// Maps a page of playlist items to tracks, skipping videos (not modeled yet).
pub fn map_playlist_items(items: &[PlaylistItem]) -> Vec<Track> {
    items.iter().filter_map(map_playlist_item).collect()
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
    fn resolve_playlist_image_prefers_custom_then_square_then_plain_then_none() {
        assert_eq!(
            resolve_playlist_image("img", "square", Some("https://x/custom.jpg")),
            Some(ImageSource::Url("https://x/custom.jpg".to_string()))
        );
        assert_eq!(
            resolve_playlist_image("img", "square", None),
            Some(ImageSource::Tidal(ImageId::new("square")))
        );
        assert_eq!(
            resolve_playlist_image("img", "", None),
            Some(ImageSource::Tidal(ImageId::new("img")))
        );
        assert_eq!(resolve_playlist_image("", "", None), None);
        // An empty `customImageUrl` string (not `null`) must not win over a real image.
        assert_eq!(
            resolve_playlist_image("img", "", Some("")),
            Some(ImageSource::Tidal(ImageId::new("img")))
        );
    }

    #[test]
    fn empty_description_maps_to_none() {
        let playlist: PlaylistResponse = serde_json::from_str(PLAYLIST_RESPONSE).unwrap();
        let mapped = map_playlist(&playlist);

        assert_eq!(
            mapped.id,
            PlaylistId::new("11111111-2222-3333-4444-555555555555")
        );
        assert_eq!(mapped.name, "Late Shift Mix");
        assert_eq!(
            mapped.creator, None,
            "get_playlist never carries a name — never fabricate one from the raw id"
        );
        assert_eq!(mapped.track_count, 6);
        assert_eq!(
            mapped.cover,
            Some(ImageSource::Tidal(ImageId::new("square-uuid"))),
            "squareImage is preferred over the non-square image"
        );
        assert_eq!(mapped.description, None);
    }

    #[test]
    fn custom_image_url_wins_over_square_and_plain_image() {
        let mut value: serde_json::Value = serde_json::from_str(PLAYLIST_RESPONSE).unwrap();
        value["customImageUrl"] = serde_json::json!("https://resources.tidal.com/custom.jpg");
        let playlist: PlaylistResponse = serde_json::from_value(value).unwrap();
        let mapped = map_playlist(&playlist);

        assert_eq!(
            mapped.cover,
            Some(ImageSource::Url(
                "https://resources.tidal.com/custom.jpg".to_string()
            ))
        );
    }

    #[test]
    fn an_empty_image_is_not_turned_into_a_broken_url() {
        let mut value: serde_json::Value = serde_json::from_str(PLAYLIST_RESPONSE).unwrap();
        value["image"] = serde_json::json!("");
        value["squareImage"] = serde_json::json!("");
        let playlist: PlaylistResponse = serde_json::from_value(value).unwrap();
        let mapped = map_playlist(&playlist);

        assert_eq!(mapped.cover, None);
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
        assert_eq!(mapped.creator, Some("Thijs".to_string()));
        assert_eq!(mapped.track_count, 0);
        assert_eq!(mapped.description, None);
        assert_eq!(
            mapped.cover, None,
            "an empty image id must not become a cover that cannot load"
        );
    }

    #[test]
    fn a_created_playlist_without_a_creator_name_shows_no_by_line() {
        let mut value: serde_json::Value = serde_json::from_str(CREATED_ENTRY).unwrap();
        value["data"]["creator"]["name"] = serde_json::Value::Null;
        value["data"]["image"] = serde_json::json!("cover-uuid");
        value["data"]["description"] = serde_json::json!("Late night only.");
        let entry: CollectionPlaylistEntry = serde_json::from_value(value).unwrap();
        let mapped = map_created_playlist(&entry);

        assert_eq!(
            mapped.creator, None,
            "never a raw id — the UI shows no \"By ...\" line instead"
        );
        assert_eq!(
            mapped.cover,
            Some(ImageSource::Tidal(ImageId::new("cover-uuid")))
        );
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
