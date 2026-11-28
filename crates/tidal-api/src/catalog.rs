use std::sync::Arc;

use app_core::{
    AlbumDetail, AlbumId, ArtistDetail, ArtistId, BoxFuture, Catalog, CoreError, HomeSection,
    PlaylistDetail, PlaylistId, SearchResults, Track,
};
use tidlers::client::models::search::config::SearchConfig;

use crate::client_handle::ClientHandle;
use crate::mapping;

/// Never load an unbounded list: stop paging once a response has fewer items than
/// the page size (exhausted) or once this many items have been collected.
const PAGE_CAP: usize = 500;
const PAGE_SIZE: u32 = 100;
/// `playlist_preview_tracks` only needs enough of the first page to find 4 distinct
/// covers for a mosaic — one small request, not the whole playlist.
const PREVIEW_PAGE_SIZE: u32 = 20;

/// `app_core::Catalog` over `tidlers`, sharing a `ClientHandle` with `TidalSession`
/// (and `TidalLibrary`) so it always sees the session's current access token.
pub struct TidalCatalog {
    handle: Arc<ClientHandle>,
}

impl TidalCatalog {
    pub fn new(handle: Arc<ClientHandle>) -> Self {
        Self { handle }
    }
}

impl Catalog for TidalCatalog {
    fn search(&self, query: String) -> BoxFuture<'_, Result<SearchResults, CoreError>> {
        Box::pin(async move {
            tracing::info!(query = %query, "tidal search");
            let response = self
                .handle
                .call(|client| {
                    let config = SearchConfig {
                        query: query.clone(),
                        limit: 50,
                        offset: 0,
                        ..Default::default()
                    };
                    async move { client.search(config).await }
                })
                .await?;
            Ok(mapping::search::map_search_results(&response))
        })
    }

    fn album(&self, id: AlbumId) -> BoxFuture<'_, Result<AlbumDetail, CoreError>> {
        Box::pin(async move {
            let album_id = id.as_str().to_string();
            tracing::info!(album_id = %album_id, "tidal get_album");
            let response = self
                .handle
                .call(|client| {
                    let album_id = album_id.clone();
                    async move { client.get_album(album_id).await }
                })
                .await?;
            let album = mapping::album::map_album_response(&response);

            let mut tracks = Vec::new();
            let mut offset = 0u32;
            loop {
                let page = self
                    .handle
                    .call(|client| {
                        let album_id = album_id.clone();
                        async move {
                            client
                                .get_album_items(album_id, Some(PAGE_SIZE), Some(offset))
                                .await
                        }
                    })
                    .await?;
                let page_len = page.items.len();
                tracing::debug!(album_id = %album_id, offset, page_len, "tidal get_album_items page");
                tracks.extend(
                    page.items
                        .iter()
                        .map(|entry| mapping::track::map_track(&entry.item)),
                );
                offset += page_len as u32;
                if page_len < PAGE_SIZE as usize || tracks.len() >= PAGE_CAP {
                    break;
                }
            }
            tracks.truncate(PAGE_CAP);

            Ok(AlbumDetail { album, tracks })
        })
    }

    fn artist(&self, id: ArtistId) -> BoxFuture<'_, Result<ArtistDetail, CoreError>> {
        Box::pin(async move {
            let artist_id = id.as_str().to_string();
            tracing::info!(artist_id = %artist_id, "tidal get_artist");
            let response = self
                .handle
                .call(|client| {
                    let artist_id = artist_id.clone();
                    async move { client.get_artist(artist_id).await }
                })
                .await?;
            let artist = mapping::artist::map_artist_response(&response);

            let mut albums = Vec::new();
            let mut offset = 0u32;
            loop {
                let page = self
                    .handle
                    .call(|client| {
                        let artist_id = artist_id.clone();
                        async move {
                            client
                                .get_artist_albums(artist_id, Some(PAGE_SIZE), Some(offset))
                                .await
                        }
                    })
                    .await?;
                let page_len = page.items.len();
                tracing::debug!(artist_id = %artist_id, offset, page_len, "tidal get_artist_albums page");
                albums.extend(page.items.iter().map(mapping::album::map_artist_album));
                offset += page_len as u32;
                if page_len < PAGE_SIZE as usize || albums.len() >= PAGE_CAP {
                    break;
                }
            }
            albums.truncate(PAGE_CAP);

            let top_tracks_page = self
                .handle
                .call(|client| {
                    let artist_id = artist_id.clone();
                    async move { client.get_artist_tracks(artist_id, Some(50), Some(0)).await }
                })
                .await?;
            tracing::debug!(
                artist_id = %artist_id,
                count = top_tracks_page.items.len(),
                "tidal get_artist_tracks"
            );
            let top_tracks = top_tracks_page
                .items
                .iter()
                .map(mapping::track::map_track)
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
            let playlist_id = id.as_str().to_string();
            tracing::info!(playlist_id = %playlist_id, "tidal get_playlist");
            let response = self
                .handle
                .call(|client| {
                    let playlist_id = playlist_id.clone();
                    async move { client.get_playlist(playlist_id).await }
                })
                .await?;
            let mut playlist = mapping::playlist::map_playlist(&response);

            let mut tracks = Vec::new();
            let mut offset = 0u32;
            loop {
                let page = self
                    .handle
                    .call(|client| {
                        let playlist_id = playlist_id.clone();
                        async move {
                            client
                                .get_playlist_items(
                                    playlist_id,
                                    Some(PAGE_SIZE),
                                    Some(offset),
                                    None,
                                    None,
                                )
                                .await
                        }
                    })
                    .await?;
                let page_len = page.items.len();
                tracing::debug!(playlist_id = %playlist_id, offset, page_len, "tidal get_playlist_items page");
                tracks.extend(mapping::playlist::map_playlist_items(&page.items));
                offset += page_len as u32;
                if page_len < PAGE_SIZE as usize || tracks.len() >= PAGE_CAP {
                    break;
                }
            }
            tracks.truncate(PAGE_CAP);
            playlist.track_ids = tracks.iter().map(|track| track.id.clone()).collect();
            playlist.creator = self.handle.resolve_creator_name(response.creator.id).await;

            Ok(PlaylistDetail { playlist, tracks })
        })
    }

    fn playlist_preview_tracks(
        &self,
        id: PlaylistId,
    ) -> BoxFuture<'_, Result<Vec<Track>, CoreError>> {
        Box::pin(async move {
            let playlist_id = id.as_str().to_string();
            tracing::info!(playlist_id = %playlist_id, "tidal get_playlist_items preview");
            let page = self
                .handle
                .call(|client| {
                    let playlist_id = playlist_id.clone();
                    async move {
                        client
                            .get_playlist_items(
                                playlist_id,
                                Some(PREVIEW_PAGE_SIZE),
                                Some(0),
                                None,
                                None,
                            )
                            .await
                    }
                })
                .await?;
            Ok(mapping::playlist::map_playlist_items(&page.items))
        })
    }

    fn home(&self) -> BoxFuture<'_, Result<Vec<HomeSection>, CoreError>> {
        Box::pin(async move {
            tracing::info!("tidal get_home_feed");
            let feed = self
                .handle
                .call(|client| async move { client.get_home_feed(50).await })
                .await?;
            let sections = mapping::home::map_home_feed(&feed);
            tracing::debug!(sections = sections.len(), "tidal home sections mapped");
            Ok(sections)
        })
    }
}
