use app_core::{AlbumId, ArtistId, ImageId, Track, TrackDuration, TrackId, TrackMeta};
use tidlers::client::models::collection::track::CollectionFavoriteTrackEntry;
use tidlers::client::models::track::Track as TidalTrack;

use super::dates::{parse_epoch_secs, parse_release_year};
use super::quality::map_quality;

/// Maps a tidlers `Track` (used by album items, playlist items, favorites and top
/// tracks) to our `Track`. A track's cover comes only from its album; a track with
/// no `album` (seen on some favorites/playlist payloads) gets an empty album id and
/// no cover rather than failing the mapping.
///
/// `ai` always comes back `false` here: TIDAL's v1 catalogue JSON carries `"ai": false`
/// on the track object (confirmed in tidlers' own `playlist.rs` test fixture), but
/// `tidlers::client::models::track::Track` has no field for it and silently drops it on
/// deserialize, and `tidal-api` has no way to reach the raw response body instead (see
/// the phase-6h report). Flip this the moment tidlers exposes the field.
pub fn map_track(track: &TidalTrack) -> Track {
    let (album_id, album_title, cover) = match &track.album {
        Some(album) => (
            AlbumId::new(album.id.to_string()),
            album.title.clone(),
            album.cover.clone().map(ImageId::new),
        ),
        None => (AlbumId::new(String::new()), String::new(), None),
    };

    Track {
        // The three sortable extras, where this payload carries them: `popularity` is
        // always there, `dateAdded` only on playlist entries, and the release year comes
        // from the embedded album (an album listing's own items have neither date).
        meta: TrackMeta {
            popularity: track.popularity,
            added_at: track.date_added.as_deref().and_then(parse_epoch_secs),
            release_year: track
                .album
                .as_ref()
                .and_then(|album| album.release_date.as_deref())
                .and_then(parse_release_year),
            ..TrackMeta::default()
        },
        id: TrackId::new(track.id.to_string()),
        title: track.title.clone(),
        artist_id: ArtistId::new(track.artist.id.to_string()),
        artist_name: track.artist.name.clone(),
        album_id,
        album_title,
        track_number: track.track_number,
        disc_number: track.volume_number,
        duration: TrackDuration::from_secs(track.duration),
        quality: map_quality(&track.audio_quality),
        explicit: track.explicit,
        ai: false,
        cover,
    }
}

/// A favorites entry: the same track, with the date **the collection** says it was
/// added. The entry's `created` is the real "date added" — the track object's own
/// `dateAdded` is null in a favorites payload — so sorting the collection by date added
/// has to come from here rather than from [`map_track`] alone.
pub fn map_favorite_track(entry: &CollectionFavoriteTrackEntry) -> Track {
    let mut track = map_track(&entry.item);
    track.meta.added_at = parse_epoch_secs(&entry.created).or(track.meta.added_at);
    track
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_core::Quality;

    /// A hand-written fixture matching `tidlers::client::models::track::Track`'s
    /// serde field names (camelCase), covering: multiple artists (only the first,
    /// primary `artist` is used), a hi-res tag in `mediaMetadata`, and an explicit
    /// flag.
    const TRACK_WITH_ALBUM: &str = r#"{
        "id": 231039906,
        "title": "Blacklight Shine",
        "duration": 176,
        "replayGain": -9.85,
        "peak": 1.0,
        "allowStreaming": true,
        "streamReady": true,
        "payToStream": false,
        "adSupportedStreamReady": true,
        "djReady": true,
        "stemReady": false,
        "streamStartDate": null,
        "premiumStreamingOnly": false,
        "trackNumber": 3,
        "volumeNumber": 2,
        "version": null,
        "popularity": 53,
        "copyright": null,
        "bpm": null,
        "key": null,
        "keyScale": null,
        "url": "http://www.tidal.com/track/231039906",
        "isrc": null,
        "editable": false,
        "explicit": true,
        "audioQuality": "HI_RES_LOSSLESS",
        "audioModes": ["STEREO"],
        "mediaMetadata": {"tags": ["LOSSLESS", "HIRES_LOSSLESS"]},
        "upload": false,
        "accessType": "PUBLIC",
        "spotlighted": false,
        "ai": false,
        "dateAdded": null,
        "index": null,
        "artist": {"id": 24959, "name": "The Mars Volta", "handle": null, "picture": null},
        "artists": [
            {"id": 24959, "name": "The Mars Volta", "handle": null, "picture": null},
            {"id": 99, "name": "Feature Artist", "handle": null, "picture": null}
        ],
        "album": {
            "id": 231039905,
            "title": "Blacklight Shine",
            "cover": "8538e8f2-3e29-4372-95a3-d3e52233a938",
            "vibrantColor": null,
            "videoCover": null,
            "releaseDate": "2022-06-21"
        },
        "mixes": null,
        "itemUuid": null
    }"#;

    /// A track with no album and no cover at all (seen on some favorites payloads).
    const TRACK_WITHOUT_ALBUM: &str = r#"{
        "id": 1,
        "title": "No Album Track",
        "duration": 100,
        "replayGain": 0.0,
        "peak": 0.0,
        "allowStreaming": true,
        "streamReady": true,
        "payToStream": false,
        "adSupportedStreamReady": true,
        "djReady": false,
        "stemReady": false,
        "streamStartDate": null,
        "premiumStreamingOnly": false,
        "trackNumber": 1,
        "volumeNumber": 1,
        "version": null,
        "popularity": 0,
        "copyright": null,
        "bpm": null,
        "key": null,
        "keyScale": null,
        "url": "http://www.tidal.com/track/1",
        "isrc": null,
        "editable": false,
        "explicit": false,
        "audioQuality": "LOW",
        "audioModes": ["STEREO"],
        "mediaMetadata": null,
        "upload": false,
        "accessType": "PUBLIC",
        "spotlighted": false,
        "dateAdded": null,
        "index": null,
        "artist": {"id": 1, "name": "Solo Artist", "handle": null, "picture": null},
        "artists": [{"id": 1, "name": "Solo Artist", "handle": null, "picture": null}],
        "album": null,
        "mixes": null,
        "itemUuid": null
    }"#;

    #[test]
    fn maps_explicit_hi_res_multi_artist_track_with_a_cover() {
        let track: TidalTrack = serde_json::from_str(TRACK_WITH_ALBUM).unwrap();
        let mapped = map_track(&track);

        assert_eq!(mapped.id, app_core::TrackId::new("231039906"));
        assert_eq!(mapped.title, "Blacklight Shine");
        assert_eq!(mapped.artist_id, app_core::ArtistId::new("24959"));
        assert_eq!(mapped.artist_name, "The Mars Volta");
        assert_eq!(mapped.album_id, app_core::AlbumId::new("231039905"));
        assert_eq!(mapped.album_title, "Blacklight Shine");
        assert_eq!(mapped.track_number, 3);
        assert_eq!(mapped.disc_number, 2);
        assert!(mapped.explicit);
        assert_eq!(mapped.quality, Quality::HiRes);
        assert_eq!(
            mapped.cover.unwrap().as_str(),
            "8538e8f2-3e29-4372-95a3-d3e52233a938"
        );
    }

    #[test]
    fn track_without_an_album_has_no_cover_and_an_empty_album_id() {
        let track: TidalTrack = serde_json::from_str(TRACK_WITHOUT_ALBUM).unwrap();
        let mapped = map_track(&track);

        assert_eq!(mapped.album_id, app_core::AlbumId::new(""));
        assert_eq!(mapped.album_title, "");
        assert!(mapped.cover.is_none());
        assert_eq!(mapped.quality, Quality::Normal);
        assert!(!mapped.explicit);
        // No "ai" field in this fixture either — the absent case.
        assert!(!mapped.ai);
    }

    #[test]
    fn maps_the_sortable_extras_the_payload_carries() {
        let track: TidalTrack = serde_json::from_str(TRACK_WITH_ALBUM).unwrap();
        let mapped = map_track(&track);
        assert_eq!(mapped.meta.popularity, 53);
        assert_eq!(mapped.meta.release_year, Some(2022));
        assert_eq!(
            mapped.meta.added_at, None,
            "this payload's dateAdded is null"
        );
    }

    #[test]
    fn a_track_without_an_album_has_no_release_year() {
        let track: TidalTrack = serde_json::from_str(TRACK_WITHOUT_ALBUM).unwrap();
        let mapped = map_track(&track);
        assert_eq!(mapped.meta.release_year, None);
        assert_eq!(mapped.meta.popularity, 0);
    }

    #[test]
    fn a_playlist_entrys_own_date_added_is_read() {
        let mut value: serde_json::Value = serde_json::from_str(TRACK_WITH_ALBUM).unwrap();
        value["dateAdded"] = serde_json::json!("2024-03-04T05:06:07.000+0000");
        let track: TidalTrack = serde_json::from_value(value).unwrap();
        assert_eq!(
            map_track(&track).meta.added_at,
            super::parse_epoch_secs("2024-03-04T05:06:07")
        );
    }

    /// A favorites entry wraps the track in `{created, item}`, and `created` is the date
    /// the collection page sorts by.
    #[test]
    fn a_favorites_entry_takes_its_date_added_from_the_entry() {
        let entry: CollectionFavoriteTrackEntry = serde_json::from_value(serde_json::json!({
            "created": "2023-11-05T08:09:10.000+0000",
            "item": serde_json::from_str::<serde_json::Value>(TRACK_WITH_ALBUM).unwrap(),
        }))
        .unwrap();
        let mapped = map_favorite_track(&entry);
        assert_eq!(
            mapped.meta.added_at,
            super::parse_epoch_secs("2023-11-05T08:09:10")
        );
        assert_eq!(mapped.title, "Blacklight Shine");
        assert_eq!(mapped.meta.popularity, 53);
    }

    #[test]
    fn ai_false_in_the_wire_fixture_maps_to_ai_false() {
        let track: TidalTrack = serde_json::from_str(TRACK_WITH_ALBUM).unwrap();
        assert!(!map_track(&track).ai);
    }

    /// `tidlers::client::models::track::Track` has no `ai` field, so it silently drops
    /// `"ai": true` on deserialize — `map_track` never even sees it. This test exists to
    /// break (loudly) the day tidlers starts exposing the field, as a reminder to flip
    /// `map_track`'s `ai: false` over to the real value instead of leaving it stale.
    #[test]
    fn ai_true_in_the_wire_fixture_is_silently_dropped_by_tidlers_today() {
        let mut value: serde_json::Value = serde_json::from_str(TRACK_WITH_ALBUM).unwrap();
        value["ai"] = serde_json::json!(true);
        let track: TidalTrack = serde_json::from_value(value).unwrap();
        assert!(!map_track(&track).ai);
    }
}
