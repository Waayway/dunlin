use app_core::{
    Album, AlbumDetail, AlbumId, Artist, ArtistDetail, ArtistId, BoxFuture, Catalog, CoreError,
    HomeItem, HomeSection, Playlist, PlaylistDetail, PlaylistId, SearchResults, Track,
};

use crate::data::{build_albums, build_artists, build_playlists, build_tracks};

/// An in-memory `Catalog` over the fixture tracks/albums/artists/playlists.
#[derive(Debug, Default, Clone, Copy)]
pub struct FakeCatalog;

impl Catalog for FakeCatalog {
    fn search(&self, query: String) -> BoxFuture<'_, Result<SearchResults, CoreError>> {
        Box::pin(async move {
            let needle = query.to_lowercase();
            let tracks: Vec<Track> = build_tracks()
                .into_iter()
                .filter(|t| {
                    t.title.to_lowercase().contains(&needle)
                        || t.artist_name.to_lowercase().contains(&needle)
                        || t.album_title.to_lowercase().contains(&needle)
                })
                .collect();
            let albums: Vec<Album> = build_albums()
                .into_iter()
                .filter(|a| {
                    a.title.to_lowercase().contains(&needle)
                        || a.artist_name.to_lowercase().contains(&needle)
                })
                .collect();
            let artists: Vec<Artist> = build_artists()
                .into_iter()
                .filter(|a| a.name.to_lowercase().contains(&needle))
                .collect();
            Ok(SearchResults {
                tracks,
                albums,
                artists,
            })
        })
    }

    fn album(&self, id: AlbumId) -> BoxFuture<'_, Result<AlbumDetail, CoreError>> {
        Box::pin(async move {
            let album = build_albums()
                .into_iter()
                .find(|a| a.id == id)
                .ok_or_else(|| CoreError::NotFound(format!("album {id}")))?;
            let tracks = build_tracks()
                .into_iter()
                .filter(|t| t.album_id == id)
                .collect();
            Ok(AlbumDetail { album, tracks })
        })
    }

    fn artist(&self, id: ArtistId) -> BoxFuture<'_, Result<ArtistDetail, CoreError>> {
        Box::pin(async move {
            let artist = build_artists()
                .into_iter()
                .find(|a| a.id == id)
                .ok_or_else(|| CoreError::NotFound(format!("artist {id}")))?;
            let albums: Vec<Album> = build_albums()
                .into_iter()
                .filter(|a| a.artist_id == id)
                .collect();
            let top_tracks = build_tracks()
                .into_iter()
                .filter(|t| t.artist_id == id)
                .take(5)
                .collect();
            Ok(ArtistDetail {
                artist,
                albums,
                top_tracks,
            })
        })
    }

    fn playlist(&self, id: PlaylistId) -> BoxFuture<'_, Result<PlaylistDetail, CoreError>> {
        Box::pin(async move {
            let playlist: Playlist = build_playlists()
                .into_iter()
                .find(|p| p.id == id)
                .ok_or_else(|| CoreError::NotFound(format!("playlist {id}")))?;
            let all_tracks = build_tracks();
            let tracks = playlist
                .track_ids
                .iter()
                .filter_map(|id| all_tracks.iter().find(|t| &t.id == id).cloned())
                .collect();
            Ok(PlaylistDetail { playlist, tracks })
        })
    }

    fn home(&self) -> BoxFuture<'_, Result<Vec<HomeSection>, CoreError>> {
        Box::pin(async move {
            let albums = build_albums();
            let recent: Vec<HomeItem> = albums
                .iter()
                .filter(|a| a.release_year.unwrap_or(0) >= 2022)
                .cloned()
                .map(HomeItem::Album)
                .collect();
            let all: Vec<HomeItem> = albums.into_iter().map(HomeItem::Album).collect();
            Ok(vec![
                HomeSection {
                    title: "New Releases".to_string(),
                    items: recent,
                },
                HomeSection {
                    title: "All Albums".to_string(),
                    items: all,
                },
            ])
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_matches_title_artist_and_album() {
        let catalog = FakeCatalog;
        let results = pollster::block_on(catalog.search("fenwick".to_string())).unwrap();
        assert!(!results.albums.is_empty());
        assert!(!results.tracks.is_empty());

        let results = pollster::block_on(catalog.search("nocturne".to_string())).unwrap();
        assert_eq!(results.albums.len(), 1);
        assert_eq!(results.albums[0].title, "Nocturne Engines");
    }

    #[test]
    fn search_is_case_insensitive_and_can_miss() {
        let catalog = FakeCatalog;
        let results = pollster::block_on(catalog.search("GRAVEL".to_string())).unwrap();
        assert!(!results.albums.is_empty());

        let results = pollster::block_on(catalog.search("nonexistent-xyz".to_string())).unwrap();
        assert!(
            results.tracks.is_empty() && results.albums.is_empty() && results.artists.is_empty()
        );
    }

    #[test]
    fn album_returns_its_own_tracks_in_order() {
        let catalog = FakeCatalog;
        let id = AlbumId::new("album-amber-static");
        let detail = pollster::block_on(catalog.album(id.clone())).unwrap();
        assert_eq!(detail.tracks.len(), 5);
        assert!(detail.tracks.iter().all(|t| t.album_id == id));
    }

    #[test]
    fn unknown_album_is_not_found() {
        let catalog = FakeCatalog;
        let id = AlbumId::new("album-does-not-exist");
        assert!(matches!(
            pollster::block_on(catalog.album(id)),
            Err(CoreError::NotFound(_))
        ));
    }

    #[test]
    fn artist_lists_only_their_own_albums() {
        let catalog = FakeCatalog;
        let id = ArtistId::new("artist-dustbowl-radio");
        let detail = pollster::block_on(catalog.artist(id)).unwrap();
        assert_eq!(detail.albums.len(), 2);
    }

    #[test]
    fn playlist_resolves_its_track_ids() {
        let catalog = FakeCatalog;
        let id = PlaylistId::new("playlist-deep-focus");
        let detail = pollster::block_on(catalog.playlist(id)).unwrap();
        assert_eq!(detail.tracks.len(), 8);
    }

    #[test]
    fn home_has_at_least_one_section_with_items() {
        let catalog = FakeCatalog;
        let sections = pollster::block_on(catalog.home()).unwrap();
        assert!(!sections.is_empty());
        assert!(sections.iter().any(|section| !section.items.is_empty()));
    }
}
