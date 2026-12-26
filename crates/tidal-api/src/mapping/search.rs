use app_core::{
    Album, AlbumId, Artist, ArtistId, ImageId, SearchResults, Track, TrackDuration, TrackId,
    TrackMeta,
};
use tidlers::client::models::search::{
    SearchAlbumHit, SearchArtistHit, SearchResultsResponse, SearchTrackHit,
};

use super::dates::parse_release_year;
use super::quality::map_quality;

pub fn map_search_results(response: &SearchResultsResponse) -> SearchResults {
    SearchResults {
        tracks: response
            .tracks
            .as_ref()
            .map(|section| section.items.iter().map(map_search_track).collect())
            .unwrap_or_default(),
        albums: response
            .albums
            .as_ref()
            .map(|section| section.items.iter().map(map_search_album).collect())
            .unwrap_or_default(),
        artists: response
            .artists
            .as_ref()
            .map(|section| section.items.iter().map(map_search_artist).collect())
            .unwrap_or_default(),
    }
}

/// `ai` always comes back `false` for both search mappers below: neither `SearchTrackHit`
/// nor `SearchAlbumHit` has a field for it (dropped by tidlers on deserialize, same
/// limitation as the other mappers — see the phase-6h report).
fn map_search_track(hit: &SearchTrackHit) -> Track {
    let (artist_id, artist_name) = hit
        .artists
        .first()
        .map(|artist| {
            (
                ArtistId::new(artist.id.unwrap_or(0).to_string()),
                artist.name.clone().unwrap_or_default(),
            )
        })
        .unwrap_or_else(|| (ArtistId::new(String::new()), String::new()));
    let (album_id, album_title, cover) = match &hit.album {
        Some(album) => (
            AlbumId::new(album.id.to_string()),
            album.title.clone(),
            Some(ImageId::new(album.cover.clone())),
        ),
        None => (AlbumId::new(String::new()), String::new(), None),
    };

    Track {
        // A search hit has no "added" date of its own (it is in nobody's collection yet)
        // but it does carry a popularity and its album's release date.
        meta: TrackMeta {
            popularity: hit.popularity,
            added_at: None,
            release_year: hit
                .album
                .as_ref()
                .and_then(|album| album.release_date.as_deref())
                .and_then(parse_release_year),
            ..TrackMeta::default()
        },
        id: TrackId::new(hit.id.to_string()),
        title: hit.title.clone(),
        artist_id,
        artist_name,
        album_id,
        album_title,
        track_number: hit.track_number.unwrap_or(1),
        disc_number: hit.volume_number.unwrap_or(1),
        duration: TrackDuration::from_secs(hit.duration),
        quality: map_quality(hit.audio_quality.as_deref().unwrap_or("")),
        explicit: hit.explicit,
        ai: false,
        cover,
    }
}

fn map_search_album(hit: &SearchAlbumHit) -> Album {
    let (artist_id, artist_name) = hit
        .artists
        .first()
        .map(|artist| {
            (
                ArtistId::new(artist.id.unwrap_or(0).to_string()),
                artist.name.clone().unwrap_or_default(),
            )
        })
        .unwrap_or_else(|| (ArtistId::new(String::new()), String::new()));

    Album {
        id: AlbumId::new(hit.id.to_string()),
        title: hit.title.clone(),
        artist_id,
        artist_name,
        release_year: hit.release_date.as_deref().and_then(parse_release_year),
        track_count: hit.number_of_tracks.unwrap_or(0),
        cover: hit.cover.clone().map(ImageId::new),
        explicit: hit.explicit.unwrap_or(false),
        ai: false,
        quality: map_quality(hit.audio_quality.as_deref().unwrap_or("")),
    }
}

fn map_search_artist(hit: &SearchArtistHit) -> Artist {
    Artist {
        id: ArtistId::new(hit.id.to_string()),
        name: hit.name.clone(),
        picture: hit.picture.clone().map(ImageId::new),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_a_full_search_response() {
        let response: SearchResultsResponse = serde_json::from_value(serde_json::json!({
            "tracks": {"items": [{
                "artifactType": "track", "id": 1, "editable": false, "title": "A Track",
                "album": {"id": 10, "title": "An Album", "version": null, "cover": "cover-id",
                    "vibrantColor": null, "videoCover": null, "releaseDate": "2023-05-01", "upload": false},
                "artists": [{"id": 5, "name": "An Artist", "handle": null, "picture": null, "userId": null, "type": null}],
                "version": null, "duration": 200, "popularity": 0, "doublePopularity": 0.0,
                "trackNumber": 2, "volumeNumber": 1, "explicit": true, "replayGain": 0.0,
                "audioQuality": "HI_RES_LOSSLESS"
            }], "totalNumberOfItems": 1, "cacheable": null},
            "albums": {"items": [{
                "artifactType": "album", "id": 10, "title": "An Album",
                "artists": [{"id": 5, "name": "An Artist", "handle": null, "picture": null, "userId": null, "type": null}],
                "cover": "cover-id", "releaseDate": "2023-05-01", "explicit": true,
                "audioQuality": "LOSSLESS", "numberOfTracks": 8
            }], "totalNumberOfItems": 1, "cacheable": null},
            "artists": {"items": [{
                "artifactType": "artist", "id": 5, "name": "An Artist", "picture": "pic-id"
            }], "totalNumberOfItems": 1, "cacheable": null},
            "playlists": null, "videos": null, "uploads": null, "genres": null,
            "contentTypeFilters": null, "topHits": null, "queryId": null
        }))
        .unwrap();

        let mapped = map_search_results(&response);

        assert_eq!(mapped.tracks.len(), 1);
        assert_eq!(mapped.tracks[0].artist_name, "An Artist");
        assert!(mapped.tracks[0].explicit);
        assert_eq!(mapped.tracks[0].quality, app_core::Quality::HiRes);

        assert_eq!(mapped.albums.len(), 1);
        assert_eq!(mapped.albums[0].release_year, Some(2023));

        assert_eq!(mapped.artists.len(), 1);
        assert_eq!(
            mapped.artists[0].picture.as_ref().unwrap().as_str(),
            "pic-id"
        );
    }

    #[test]
    fn missing_sections_map_to_empty_lists() {
        let response: SearchResultsResponse = serde_json::from_value(serde_json::json!({
            "tracks": null, "albums": null, "artists": null, "playlists": null,
            "videos": null, "uploads": null, "genres": null, "contentTypeFilters": null,
            "topHits": null, "queryId": null
        }))
        .unwrap();
        let mapped = map_search_results(&response);

        assert!(mapped.tracks.is_empty());
        assert!(mapped.albums.is_empty());
        assert!(mapped.artists.is_empty());
    }

    #[test]
    fn track_with_no_artists_or_album_gets_safe_defaults() {
        let response: SearchResultsResponse = serde_json::from_value(serde_json::json!({
            "tracks": {"items": [{
                "artifactType": "track", "id": 1, "editable": false, "title": "A Track",
                "album": null, "artists": [], "version": null, "duration": 200,
                "popularity": 0, "doublePopularity": 0.0, "trackNumber": null,
                "volumeNumber": null, "explicit": false, "replayGain": 0.0, "audioQuality": null
            }], "totalNumberOfItems": 1, "cacheable": null},
            "albums": null, "artists": null, "playlists": null, "videos": null,
            "uploads": null, "genres": null, "contentTypeFilters": null, "topHits": null,
            "queryId": null
        }))
        .unwrap();
        let mapped = map_search_results(&response);

        assert_eq!(mapped.tracks[0].artist_name, "");
        assert_eq!(mapped.tracks[0].album_id, AlbumId::new(""));
        assert!(mapped.tracks[0].cover.is_none());
    }
}
