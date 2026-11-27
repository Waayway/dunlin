use app_core::{Artist, ArtistId, ImageId};
use tidlers::client::models::artist::ArtistResponse;
use tidlers::client::models::collection::artist::CollectionArtistDetails;

pub fn map_artist_response(artist: &ArtistResponse) -> Artist {
    Artist {
        id: ArtistId::new(artist.id.to_string()),
        name: artist.name.clone(),
        picture: artist.picture.clone().map(ImageId::new),
    }
}

/// A followed artist, from `get_collection_artists` (favorite artists).
pub fn map_followed_artist(artist: &CollectionArtistDetails) -> Artist {
    Artist {
        id: ArtistId::new(artist.id.to_string()),
        name: artist.name.clone(),
        picture: artist.picture.clone().map(ImageId::new),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_an_artist_with_a_picture() {
        let artist: ArtistResponse = serde_json::from_value(serde_json::json!({
            "artistRoles": [], "artistTypes": [], "handle": null, "id": 24959,
            "mixes": null, "name": "The Mars Volta", "picture": "bb43a530-957f-48b8",
            "popularity": 42, "selectedAlbumCoverFallback": null, "spotlighted": false,
            "url": "http://www.tidal.com/artist/24959", "userId": null
        }))
        .unwrap();
        let mapped = map_artist_response(&artist);

        assert_eq!(mapped.id, ArtistId::new("24959"));
        assert_eq!(mapped.name, "The Mars Volta");
        assert_eq!(mapped.picture.unwrap().as_str(), "bb43a530-957f-48b8");
    }

    #[test]
    fn followed_artist_with_no_picture_maps_to_none() {
        let artist: CollectionArtistDetails = serde_json::from_value(serde_json::json!({
            "id": 3575706, "name": "The Hacker", "picture": null, "popularity": 53,
            "doublePopularity": 0.5, "artistTypes": [], "artistRoles": [], "mixes": null,
            "vibrantColor": null, "selectedAlbumCoverFallback": null, "handle": null,
            "userId": null, "url": "http://www.tidal.com/artist/3575706",
            "trn": "trn:artist:3575706", "itemType": "ARTIST"
        }))
        .unwrap();
        let mapped = map_followed_artist(&artist);

        assert_eq!(mapped.id, ArtistId::new("3575706"));
        assert_eq!(mapped.name, "The Hacker");
        assert!(mapped.picture.is_none());
    }
}
