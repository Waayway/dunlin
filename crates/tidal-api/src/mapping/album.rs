use app_core::{Album, AlbumId, ArtistId, ImageId};
use tidlers::client::models::album::{Album as EmbeddedAlbum, AlbumResponse, ArtistAlbum};

use super::dates::parse_release_year;
use super::quality::map_quality;

/// `ai` always comes back `false` from every mapper in this file: TIDAL's v1 catalogue
/// JSON carries `"ai": false` on the album object too (confirmed in tidlers' own
/// `home.rs` test fixture), but none of `AlbumResponse`/`ArtistAlbum`/`EmbeddedAlbum`
/// have a field for it, so it is silently dropped before we see it, and `tidal-api` has
/// no way to reach the raw response body instead (see the phase-6h report). Flip this
/// the moment tidlers exposes the field.
///
/// Maps the full `get_album` response. Its `cover`/`artist` are always present.
pub fn map_album_response(album: &AlbumResponse) -> Album {
    Album {
        id: AlbumId::new(album.id.to_string()),
        title: album.title.clone(),
        artist_id: ArtistId::new(album.artist.id.to_string()),
        artist_name: album.artist.name.clone(),
        release_year: parse_release_year(&album.release_date),
        track_count: album.number_of_tracks,
        cover: Some(ImageId::new(album.cover.clone())),
        explicit: album.explicit,
        ai: false,
        quality: map_quality(&album.audio_quality),
    }
}

/// `get_artist_albums` returns a separately-typed but identically-shaped struct.
pub fn map_artist_album(album: &ArtistAlbum) -> Album {
    Album {
        id: AlbumId::new(album.id.to_string()),
        title: album.title.clone(),
        artist_id: ArtistId::new(album.artist.id.to_string()),
        artist_name: album.artist.name.clone(),
        release_year: parse_release_year(&album.release_date),
        track_count: album.number_of_tracks,
        cover: Some(ImageId::new(album.cover.clone())),
        explicit: album.explicit,
        ai: false,
        quality: map_quality(&album.audio_quality),
    }
}

/// The loose embedded `Album` used in favorite-album entries: everything but the
/// id/title is optional, since a minimal entry is still a valid response.
pub fn map_favorite_album(album: &EmbeddedAlbum) -> Album {
    let (artist_id, artist_name) = match &album.artist {
        Some(artist) => (ArtistId::new(artist.id.to_string()), artist.name.clone()),
        None => (ArtistId::new(String::new()), String::new()),
    };
    Album {
        id: AlbumId::new(album.id.to_string()),
        title: album.title.clone(),
        artist_id,
        artist_name,
        release_year: album.release_date.as_deref().and_then(parse_release_year),
        track_count: album.number_of_tracks.unwrap_or(0),
        cover: album.cover.clone().map(ImageId::new),
        explicit: album.explicit.unwrap_or(false),
        ai: false,
        quality: map_quality(album.audio_quality.as_deref().unwrap_or("")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALBUM_RESPONSE: &str = r#"{
        "id": 9621920, "title": "Missa in memoriam", "duration": 1758,
        "streamReady": true, "payToStream": false, "adSupportedStreamReady": true,
        "djReady": true, "stemReady": false, "streamStartDate": "2010-01-01T00:00:00.000+0000",
        "allowStreaming": true, "premiumStreamingOnly": false,
        "numberOfTracks": 5, "numberOfVideos": 0, "numberOfVolumes": 1,
        "releaseDate": "2006-07-04", "copyright": "c", "type": "ALBUM",
        "version": null, "url": "https://tidal.com/album/9621920", "cover": "abc-def",
        "vibrantColor": null, "videoCover": null, "explicit": true, "upc": "1",
        "popularity": 1, "audioQuality": "HI_RES_LOSSLESS", "audioModes": ["STEREO"],
        "mediaMetadata": {"tags": ["LOSSLESS", "HIRES_LOSSLESS"]},
        "upload": false,
        "artist": {"id": 1, "name": "Arrigo Barnabe", "handle": null, "picture": null},
        "artists": [{"id": 1, "name": "Arrigo Barnabe", "handle": null, "picture": null}]
    }"#;

    #[test]
    fn maps_an_explicit_hi_res_album_with_a_cover() {
        let album: AlbumResponse = serde_json::from_str(ALBUM_RESPONSE).unwrap();
        let mapped = map_album_response(&album);

        assert_eq!(mapped.id, AlbumId::new("9621920"));
        assert_eq!(mapped.artist_name, "Arrigo Barnabe");
        assert_eq!(mapped.release_year, Some(2006));
        assert_eq!(mapped.track_count, 5);
        assert!(mapped.explicit);
        assert_eq!(mapped.quality, app_core::Quality::HiRes);
        assert_eq!(mapped.cover.unwrap().as_str(), "abc-def");
        // No "ai" field in this fixture — the absent case.
        assert!(!mapped.ai);
    }

    #[test]
    fn ai_false_in_the_wire_fixture_maps_to_ai_false() {
        let mut value: serde_json::Value = serde_json::from_str(ALBUM_RESPONSE).unwrap();
        value["ai"] = serde_json::json!(false);
        let album: AlbumResponse = serde_json::from_value(value).unwrap();
        assert!(!map_album_response(&album).ai);
    }

    /// `AlbumResponse` has no `ai` field, so it silently drops `"ai": true` on
    /// deserialize — `map_album_response` never even sees it. This test exists to break
    /// (loudly) the day tidlers starts exposing the field, as a reminder to flip
    /// `map_album_response`'s `ai: false` over to the real value instead of leaving it
    /// stale.
    #[test]
    fn ai_true_in_the_wire_fixture_is_silently_dropped_by_tidlers_today() {
        let mut value: serde_json::Value = serde_json::from_str(ALBUM_RESPONSE).unwrap();
        value["ai"] = serde_json::json!(true);
        let album: AlbumResponse = serde_json::from_value(value).unwrap();
        assert!(!map_album_response(&album).ai);
    }

    #[test]
    fn favorite_album_with_only_id_and_title_gets_safe_defaults() {
        let album: EmbeddedAlbum =
            serde_json::from_value(serde_json::json!({"id": 123, "title": "Minimal"})).unwrap();
        let mapped = map_favorite_album(&album);

        assert_eq!(mapped.id, AlbumId::new("123"));
        assert_eq!(mapped.artist_name, "");
        assert_eq!(mapped.track_count, 0);
        assert!(!mapped.explicit);
        assert!(mapped.cover.is_none());
        assert_eq!(mapped.release_year, None);
    }

    #[test]
    fn favorite_album_with_null_enrichment_fields_still_maps() {
        let album: EmbeddedAlbum = serde_json::from_value(serde_json::json!({
            "id": 7, "title": "Null Fields", "artist": null, "cover": null,
            "numberOfTracks": null, "explicit": null, "audioQuality": null
        }))
        .unwrap();
        let mapped = map_favorite_album(&album);

        assert_eq!(mapped.artist_name, "");
        assert_eq!(mapped.track_count, 0);
        assert!(!mapped.explicit);
        assert!(mapped.cover.is_none());
    }
}
