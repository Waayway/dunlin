use app_core::{
    Album, AlbumId, Artist, ArtistId, HomeItem, HomeSection, ImageId, Playlist, PlaylistId,
};
use tidlers::client::models::home::{
    HomeAlbumData, HomeArtistData, HomeFeedWeb, HomeItem as WireHomeItem, HomeListItem,
    HomePlaylistData, HomeShortcutItem,
};

use super::dates::parse_release_year;
use super::playlist::resolve_playlist_image;
use super::quality::map_quality;

/// Maps the home feed's shelves. Each module becomes a `HomeSection`; track, mix
/// and deep-link items (and any module made only of them) are skipped with a debug
/// log, since they are not modeled yet.
pub fn map_home_feed(feed: &HomeFeedWeb) -> Vec<HomeSection> {
    feed.items.iter().map(map_module).collect()
}

fn map_module(item: &WireHomeItem) -> HomeSection {
    match item {
        WireHomeItem::HomeShortcutList { inner } => HomeSection {
            title: inner.title.clone(),
            items: inner.items.iter().filter_map(map_shortcut_item).collect(),
        },
        WireHomeItem::HomeHorizontalList { inner } => section(&inner.title, &inner.items),
        WireHomeItem::HomeHorizontalListWithContext { inner } => {
            section(&inner.title, &inner.items)
        }
        WireHomeItem::HomeVerticalListCard { inner } => section(&inner.title, &inner.items),
        WireHomeItem::HomeTrackList { inner } => {
            tracing::debug!(
                module = %inner.title,
                "home TRACK_LIST module has no modeled items yet; leaving it empty"
            );
            HomeSection {
                title: inner.title.clone(),
                items: Vec::new(),
            }
        }
    }
}

fn section(title: &str, items: &[HomeListItem]) -> HomeSection {
    HomeSection {
        title: title.to_string(),
        items: items.iter().filter_map(map_list_item).collect(),
    }
}

fn map_list_item(item: &HomeListItem) -> Option<HomeItem> {
    match item {
        HomeListItem::Album(album) => Some(HomeItem::Album(map_home_album(&album.data))),
        HomeListItem::Playlist(playlist) => {
            Some(HomeItem::Playlist(map_home_playlist(&playlist.data)))
        }
        HomeListItem::Artist(artist) => Some(HomeItem::Artist(map_home_artist(&artist.data))),
        HomeListItem::Mix(_) => {
            tracing::debug!("skipping home mix item: mixes are not modeled yet");
            None
        }
        HomeListItem::Track(_) => {
            tracing::debug!(
                "skipping home track item: tracks are not modeled on the home page yet"
            );
            None
        }
        HomeListItem::DeepLink(_) => {
            tracing::debug!("skipping home deep-link item");
            None
        }
        HomeListItem::Unknown(_) => {
            tracing::debug!("skipping an unrecognized home item");
            None
        }
    }
}

fn map_shortcut_item(item: &HomeShortcutItem) -> Option<HomeItem> {
    match item {
        HomeShortcutItem::Album(album) => Some(HomeItem::Album(map_home_album(&album.data))),
        HomeShortcutItem::Playlist(playlist) => {
            Some(HomeItem::Playlist(map_home_playlist(&playlist.data)))
        }
        HomeShortcutItem::Mix(_) => {
            tracing::debug!("skipping shortcut mix item: mixes are not modeled yet");
            None
        }
        HomeShortcutItem::DeepLink(_) => {
            tracing::debug!("skipping shortcut deep-link item");
            None
        }
        HomeShortcutItem::Unknown(_) => {
            tracing::debug!("skipping an unrecognized shortcut item");
            None
        }
    }
}

/// `ai` always comes back `false`: `HomeAlbumData` has no field for it (dropped by
/// tidlers on deserialize, same limitation as the other mappers — see the phase-6h
/// report). Home-feed track/mix items are skipped before mapping at all (see
/// `map_list_item`/`map_shortcut_item` above), so their `isAI`/`ai` never comes up here.
fn map_home_album(data: &HomeAlbumData) -> Album {
    let (artist_id, artist_name) = data
        .artists
        .iter()
        .find(|artist| artist.main)
        .or_else(|| data.artists.first())
        .map(|artist| (ArtistId::new(artist.id.to_string()), artist.name.clone()))
        .unwrap_or_else(|| (ArtistId::new(String::new()), String::new()));

    Album {
        id: AlbumId::new(data.id.to_string()),
        title: data.title.clone(),
        artist_id,
        artist_name,
        release_year: parse_release_year(&data.release_date),
        track_count: data.number_of_tracks,
        cover: Some(ImageId::new(data.cover.clone())),
        explicit: data.explicit,
        ai: false,
        quality: map_quality(&data.audio_quality),
    }
}

/// `HomePlaylistData.creator` carries a display name, unlike `get_playlist`'s bare
/// id-only creator, so a home-page playlist card can show "by <name>" — but never a
/// raw id when TIDAL doesn't supply one.
fn map_home_playlist(data: &HomePlaylistData) -> Playlist {
    Playlist {
        id: PlaylistId::new(data.uuid.clone()),
        name: data.title.clone(),
        track_ids: Vec::new(),
        cover: resolve_playlist_image(
            data.image.as_deref().unwrap_or(""),
            data.square_image.as_deref().unwrap_or(""),
            None,
        ),
        creator: data.creator.name.clone(),
        track_count: data.number_of_tracks,
        description: (!data.description.is_empty()).then(|| data.description.clone()),
    }
}

fn map_home_artist(data: &HomeArtistData) -> Artist {
    Artist {
        id: ArtistId::new(data.id.to_string()),
        name: data.name.clone(),
        picture: data.picture.clone().map(ImageId::new),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn album_data_json() -> serde_json::Value {
        serde_json::json!({
            "id": 1, "title": "An Album",
            "artists": [{"id": 5, "name": "An Artist", "handle": null, "picture": null, "main": true, "userId": null}],
            "duration": 100, "cover": "cover-id", "vibrantColor": null, "videoCover": null,
            "copyright": "c", "numberOfVolumes": 1, "numberOfTracks": 8, "numberOfVideos": 0,
            "popularity": 0, "doublePopularity": 0.0, "version": null, "releaseDate": "2024-03-02",
            "type": "ALBUM", "explicit": true, "upc": "1", "audioQuality": "HI_RES_LOSSLESS",
            "masterAlbum": null, "allowStreaming": true, "streamStartDate": "2024-03-02",
            "streamReady": true, "payToStream": false, "audioModes": ["STEREO"],
            "adSupportedStreamReady": true, "mediaMetadata": {"tags": ["LOSSLESS", "HIRES_LOSSLESS"]},
            "providerId": 1, "providerName": "p", "djReady": true, "stemReady": false,
            "upload": false, "accessType": "PUBLIC", "createdAt": null, "userId": null,
            "artworkId": null
        })
    }

    #[test]
    fn maps_an_explicit_hi_res_album_shelf_item() {
        let data: HomeAlbumData = serde_json::from_value(album_data_json()).unwrap();
        let mapped = map_home_album(&data);

        assert_eq!(mapped.artist_name, "An Artist");
        assert_eq!(mapped.release_year, Some(2024));
        assert!(mapped.explicit);
        assert_eq!(mapped.quality, app_core::Quality::HiRes);
    }

    fn playlist_data_json() -> serde_json::Value {
        serde_json::json!({
            "uuid": "11111111-2222-3333-4444-555555555555", "type": "USER",
            "creator": {"id": 42, "name": null, "picture": null, "type": "USER"},
            "curators": [], "contentBehavior": "UNRESTRICTED", "sharingLevel": "PRIVATE",
            "status": "READY", "source": "USER", "title": "A Playlist", "description": "",
            "image": "img-uuid", "squareImage": null, "artworkId": null,
            "url": "https://tidal.com/playlist/x", "created": "2026-01-01T00:00:00.000+0000",
            "lastUpdated": "2026-01-01T00:00:00.000+0000",
            "lastItemAddedAt": "2026-01-01T00:00:00.000+0000",
            "duration": 0, "numberOfTracks": 3, "numberOfVideos": 0,
            "promotedArtists": [], "trn": "trn:playlist:x"
        })
    }

    #[test]
    fn a_home_playlist_with_no_creator_name_shows_no_by_line_not_a_raw_id() {
        let data: HomePlaylistData = serde_json::from_value(playlist_data_json()).unwrap();
        let mapped = map_home_playlist(&data);

        assert_eq!(mapped.creator, None);
        assert_eq!(
            mapped.cover,
            Some(app_core::ImageSource::Tidal(ImageId::new("img-uuid")))
        );
    }

    #[test]
    fn a_home_playlist_creator_name_is_kept_when_present() {
        let mut value = playlist_data_json();
        value["creator"]["name"] = serde_json::json!("Thijs");
        let data: HomePlaylistData = serde_json::from_value(value).unwrap();
        let mapped = map_home_playlist(&data);

        assert_eq!(mapped.creator, Some("Thijs".to_string()));
    }

    #[test]
    fn home_feed_skips_track_list_modules_but_keeps_horizontal_lists() {
        let feed: HomeFeedWeb = serde_json::from_value(serde_json::json!({
            "uuid": "feed-uuid",
            "page": {"cursor": null},
            "header": {"vibes": {"items": []}},
            "items": [
                {
                    "type": "HORIZONTAL_LIST", "moduleId": "M1", "title": "New Releases",
                    "icons": [], "showQuickPlay": false, "viewAll": null,
                    "items": [{"type": "ALBUM", "following": false, "data": album_data_json()}],
                    "subtitle": null
                },
                {
                    "type": "TRACK_LIST", "moduleId": "M2", "title": "Recommended tracks",
                    "icons": [], "items": [], "subtitle": null, "viewAll": null
                }
            ]
        }))
        .unwrap();

        let sections = map_home_feed(&feed);
        assert_eq!(sections.len(), 2);
        assert_eq!(sections[0].title, "New Releases");
        assert_eq!(sections[0].items.len(), 1);
        assert!(matches!(sections[0].items[0], HomeItem::Album(_)));
        assert_eq!(sections[1].title, "Recommended tracks");
        assert!(sections[1].items.is_empty());
    }
}
