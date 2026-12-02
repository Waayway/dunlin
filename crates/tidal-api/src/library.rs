use std::sync::Arc;

use app_core::{
    Album, AlbumId, Artist, ArtistId, BoxFuture, CoreError, Library, Playlist, PlaylistId, Track,
    TrackId,
};
use tidlers::client::models::ResourceType;
use tidlers::client::models::collection::SharingLevel;

use crate::client_handle::ClientHandle;
use crate::mapping;
use crate::paging::{self, Page};

const PAGE_SIZE: u32 = 100;

/// The page size for the favourite ARTISTS, which TIDAL caps lower than every other list here.
/// It refuses 100 with `HTTP 400 {"description":"getArtistsInFolder.limit: must be less than or
/// equal to 50", "error":"BAD_REQUEST"}` (seen on the owner's phone and desktop, 2026-12-01), and
/// that one refusal used to fail the whole favourites load and blank every heart. The artists
/// call pages by cursor, so a smaller page only means more requests, not missing artists.
const ARTISTS_PAGE_SIZE: u32 = 50;

// A compile-time guard: nobody raises it back over what TIDAL accepts.
const _: () = assert!(ARTISTS_PAGE_SIZE <= 50);

/// `app_core::Library` over `tidlers`, sharing a `ClientHandle` with `TidalSession`
/// (and `TidalCatalog`) so it always sees the session's current access token.
pub struct TidalLibrary {
    handle: Arc<ClientHandle>,
}

impl TidalLibrary {
    pub fn new(handle: Arc<ClientHandle>) -> Self {
        Self { handle }
    }
}

impl Library for TidalLibrary {
    fn favorite_tracks(&self) -> BoxFuture<'_, Result<Vec<Track>, CoreError>> {
        Box::pin(async move {
            tracing::info!("tidal get_collection_track_favorites");
            paging::paginate(
                "favorite_tracks",
                PAGE_SIZE,
                |limit, offset| async move {
                    let page = self
                        .handle
                        .call(move |client| async move {
                            client
                                .get_collection_track_favorites(Some(limit), Some(offset))
                                .await
                        })
                        .await?;
                    if offset == 0 {
                        tracing::info!(
                            requested_limit = limit,
                            returned_limit = page.limit,
                            returned_offset = page.offset,
                            total = page.total_number_of_items,
                            "tidal favorite tracks first page"
                        );
                    }
                    Ok(Page {
                        items: page.items,
                        total: u32::try_from(page.total_number_of_items).ok(),
                    })
                },
                |entry| entry.item.id,
                |entry| Some(mapping::track::map_favorite_track(&entry)),
            )
            .await
            .map(|paged| paged.items)
        })
    }

    fn favorite_albums(&self) -> BoxFuture<'_, Result<Vec<Album>, CoreError>> {
        Box::pin(async move {
            tracing::info!("tidal get_collection_album_favorites");
            paging::paginate(
                "favorite_albums",
                PAGE_SIZE,
                |limit, offset| async move {
                    let page = self
                        .handle
                        .call(move |client| async move {
                            client
                                .get_collection_album_favorites(Some(limit), Some(offset))
                                .await
                        })
                        .await?;
                    if offset == 0 {
                        tracing::info!(
                            requested_limit = limit,
                            returned_limit = page.limit,
                            returned_offset = page.offset,
                            total = page.total_number_of_items,
                            "tidal favorite albums first page"
                        );
                    }
                    Ok(Page {
                        items: page.items,
                        total: u32::try_from(page.total_number_of_items).ok(),
                    })
                },
                |entry| entry.item.id,
                |entry| Some(mapping::album::map_favorite_album(&entry.item)),
            )
            .await
            .map(|paged| paged.items)
        })
    }

    fn favorite_artists(&self) -> BoxFuture<'_, Result<Vec<Artist>, CoreError>> {
        Box::pin(async move {
            tracing::info!("tidal get_collection_artists");
            let mut artists = Vec::new();
            let mut cursor: Option<String> = None;
            loop {
                let page = self
                    .handle
                    .call(|client| {
                        let cursor = cursor.clone();
                        async move {
                            client
                                .get_collection_artists(ARTISTS_PAGE_SIZE, cursor)
                                .await
                        }
                    })
                    .await?;
                tracing::debug!(count = page.items.len(), "tidal favorite artists page");
                artists.extend(
                    page.items
                        .iter()
                        .map(|entry| mapping::artist::map_followed_artist(&entry.data)),
                );
                cursor = page.cursor;
                if cursor.is_none() {
                    break;
                }
                if artists.len() >= paging::SAFETY_CEILING {
                    tracing::warn!(
                        count = artists.len(),
                        "tidal favorite artists: hit the safety ceiling; the list was cut"
                    );
                    break;
                }
            }
            tracing::info!(
                received = artists.len(),
                "tidal favorite artists: list loaded"
            );
            Ok(artists)
        })
    }

    fn playlists(&self) -> BoxFuture<'_, Result<Vec<Playlist>, CoreError>> {
        Box::pin(async move {
            tracing::info!("tidal list_playlists_page");
            paging::paginate(
                "playlists",
                PAGE_SIZE,
                |limit, offset| async move {
                    let page = self
                        .handle
                        .call(move |client| async move {
                            client.list_playlists_page(limit, offset).await
                        })
                        .await?;
                    Ok(Page {
                        items: page.items,
                        // `UserPlaylistsResponse` carries no total at all.
                        total: None,
                    })
                },
                |entry| entry.uuid.clone(),
                |entry| Some(mapping::playlist::map_playlist(&entry)),
            )
            .await
            .map(|paged| paged.items)
        })
    }

    fn add_favorite_track(&self, id: TrackId) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            let track_id = id.as_str().to_string();
            tracing::info!(track_id = %track_id, "tidal add_to_favorites track");
            self.handle
                .call(|client| {
                    let track_id = track_id.clone();
                    async move {
                        client
                            .add_to_favorites(ResourceType::Tracks, track_id)
                            .await
                    }
                })
                .await
        })
    }

    fn remove_favorite_track(&self, id: TrackId) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            let track_id = id.as_str().to_string();
            tracing::info!(track_id = %track_id, "tidal remove_from_favorites track");
            self.handle
                .call(|client| {
                    let track_id = track_id.clone();
                    async move {
                        client
                            .remove_from_favorites(ResourceType::Tracks, track_id)
                            .await
                    }
                })
                .await
        })
    }

    fn add_favorite_album(&self, id: AlbumId) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            let album_id = id.as_str().to_string();
            tracing::info!(album_id = %album_id, "tidal add_to_favorites album");
            self.handle
                .call(|client| {
                    let album_id = album_id.clone();
                    async move {
                        client
                            .add_to_favorites(ResourceType::Albums, album_id)
                            .await
                    }
                })
                .await
        })
    }

    fn remove_favorite_album(&self, id: AlbumId) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            let album_id = id.as_str().to_string();
            tracing::info!(album_id = %album_id, "tidal remove_from_favorites album");
            self.handle
                .call(|client| {
                    let album_id = album_id.clone();
                    async move {
                        client
                            .remove_from_favorites(ResourceType::Albums, album_id)
                            .await
                    }
                })
                .await
        })
    }

    fn add_favorite_artist(&self, id: ArtistId) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            let artist_id = id.as_str().to_string();
            tracing::info!(artist_id = %artist_id, "tidal add_to_favorites artist");
            self.handle
                .call(|client| {
                    let artist_id = artist_id.clone();
                    async move {
                        client
                            .add_to_favorites(ResourceType::Artists, artist_id)
                            .await
                    }
                })
                .await
        })
    }

    fn remove_favorite_artist(&self, id: ArtistId) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            let artist_id = id.as_str().to_string();
            tracing::info!(artist_id = %artist_id, "tidal remove_from_favorites artist");
            self.handle
                .call(|client| {
                    let artist_id = artist_id.clone();
                    async move {
                        client
                            .remove_from_favorites(ResourceType::Artists, artist_id)
                            .await
                    }
                })
                .await
        })
    }

    fn add_favorite_playlist(&self, id: PlaylistId) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            let playlist_id = id.as_str().to_string();
            tracing::info!(playlist_id = %playlist_id, "tidal add_to_favorites playlist");
            self.handle
                .call(|client| {
                    let playlist_id = playlist_id.clone();
                    async move {
                        client
                            .add_to_favorites(ResourceType::Playlists, playlist_id)
                            .await
                    }
                })
                .await
        })
    }

    fn remove_favorite_playlist(&self, id: PlaylistId) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            let playlist_id = id.as_str().to_string();
            tracing::info!(playlist_id = %playlist_id, "tidal remove_from_favorites playlist");
            self.handle
                .call(|client| {
                    let playlist_id = playlist_id.clone();
                    async move {
                        client
                            .remove_from_favorites(ResourceType::Playlists, playlist_id)
                            .await
                    }
                })
                .await
        })
    }

    fn create_playlist(
        &self,
        title: String,
        description: String,
        public: bool,
    ) -> BoxFuture<'_, Result<Playlist, CoreError>> {
        Box::pin(async move {
            tracing::info!(public, "tidal create_playlist");
            let sharing = if public {
                SharingLevel::Public
            } else {
                SharingLevel::Private
            };
            let entry = self
                .handle
                .call(|client| {
                    let (title, description) = (title.clone(), description.clone());
                    let sharing = sharing.clone();
                    // `None` for the parent folder means the collection's root.
                    async move {
                        client
                            .create_playlist(title, description, Some(sharing), None)
                            .await
                    }
                })
                .await?;
            Ok(mapping::playlist::map_created_playlist(&entry))
        })
    }

    fn add_tracks_to_playlist(
        &self,
        playlist: PlaylistId,
        tracks: Vec<TrackId>,
    ) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            let playlist_id = playlist.as_str().to_string();
            let track_ids: Vec<String> = tracks.iter().map(|id| id.as_str().to_string()).collect();
            tracing::info!(
                playlist_id = %playlist_id,
                count = track_ids.len(),
                "tidal add_items_to_playlist"
            );
            self.handle
                .call(|client| {
                    let (playlist_id, track_ids) = (playlist_id.clone(), track_ids.clone());
                    // `None` appends; tidlers fetches the playlist's current ETag itself.
                    async move {
                        client
                            .add_items_to_playlist(playlist_id, track_ids, None)
                            .await
                    }
                })
                .await
        })
    }

    fn remove_track_from_playlist(
        &self,
        playlist: PlaylistId,
        index: usize,
    ) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            let playlist_id = playlist.as_str().to_string();
            tracing::info!(playlist_id = %playlist_id, index, "tidal remove_items_from_playlist");
            self.handle
                .call(|client| {
                    let playlist_id = playlist_id.clone();
                    async move {
                        client
                            .remove_items_from_playlist(playlist_id, vec![index as u64], None, None)
                            .await
                    }
                })
                .await
        })
    }

    fn delete_playlist(&self, playlist: PlaylistId) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            let playlist_id = playlist.as_str().to_string();
            tracing::info!(playlist_id = %playlist_id, "tidal delete_playlist");
            self.handle
                .call(|client| {
                    let playlist_id = playlist_id.clone();
                    async move { client.delete_playlist(playlist_id).await }
                })
                .await
        })
    }
}
