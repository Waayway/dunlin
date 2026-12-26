use std::sync::Arc;

use app_core::{
    AlbumDetail, AlbumId, ArtistDetail, ArtistId, BoxFuture, Catalog, CoreError, HomeSection,
    PlaylistDetail, PlaylistId, SearchResults, Track,
};
use tidlers::client::models::search::config::SearchConfig;

use crate::client_handle::ClientHandle;
use crate::mapping;
use crate::paging::{self, Page};

/// The page size every list endpoint in this file pages with. Verified against the
/// vendored `tidlers` source (`client/api/album.rs`, `artist.rs`,
/// `collection/playlist.rs`): `get_album_items`, `get_artist_albums`,
/// `get_artist_tracks` and `get_playlist_items` each refuse a `limit` over 100 with
/// `TidalError::InvalidArgument` before the request is even sent, and none of the
/// four has been seen to refuse 100 the way favourite artists refuses over 50 (see
/// `library.rs`'s `ARTISTS_PAGE_SIZE`). Real TIDAL behaviour at this limit is
/// otherwise unproven here — no account, no network on this host.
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

            let tracks = paging::paginate(
                "album_items",
                PAGE_SIZE,
                |limit, offset| {
                    let album_id = album_id.clone();
                    async move {
                        let page = self
                            .handle
                            .call(move |client| {
                                let album_id = album_id.clone();
                                async move {
                                    client
                                        .get_album_items(album_id, Some(limit), Some(offset))
                                        .await
                                }
                            })
                            .await?;
                        Ok(Page {
                            items: page.items,
                            total: u32::try_from(page.total_number_of_items).ok(),
                        })
                    }
                },
                |entry| entry.item.id,
                |entry| Some(mapping::track::map_track(&entry.item)),
            )
            .await?
            .items;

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

            let albums = paging::paginate(
                "artist_albums",
                PAGE_SIZE,
                |limit, offset| {
                    let artist_id = artist_id.clone();
                    async move {
                        let page = self
                            .handle
                            .call(move |client| {
                                let artist_id = artist_id.clone();
                                async move {
                                    client
                                        .get_artist_albums(artist_id, Some(limit), Some(offset))
                                        .await
                                }
                            })
                            .await?;
                        Ok(Page {
                            items: page.items,
                            total: Some(page.total_number_of_items),
                        })
                    }
                },
                |album| album.id,
                |album| Some(mapping::album::map_artist_album(&album)),
            )
            .await?
            .items;

            let top_tracks = paging::paginate(
                "artist_top_tracks",
                PAGE_SIZE,
                |limit, offset| {
                    let artist_id = artist_id.clone();
                    async move {
                        let page = self
                            .handle
                            .call(move |client| {
                                let artist_id = artist_id.clone();
                                async move {
                                    client
                                        .get_artist_tracks(artist_id, Some(limit), Some(offset))
                                        .await
                                }
                            })
                            .await?;
                        Ok(Page {
                            items: page.items,
                            total: Some(page.total_number_of_items),
                        })
                    }
                },
                |track| track.id,
                |track| Some(mapping::track::map_track(&track)),
            )
            .await?
            .items;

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

            let paged = paging::paginate(
                "playlist_items",
                PAGE_SIZE,
                |limit, offset| {
                    let playlist_id = playlist_id.clone();
                    async move {
                        let page = self
                            .handle
                            .call(move |client| {
                                let playlist_id = playlist_id.clone();
                                async move {
                                    client
                                        .get_playlist_items(
                                            playlist_id,
                                            Some(limit),
                                            Some(offset),
                                            None,
                                            None,
                                        )
                                        .await
                                }
                            })
                            .await?;
                        Ok(Page {
                            items: page.items,
                            total: u32::try_from(page.total_number_of_items).ok(),
                        })
                    }
                },
                mapping::playlist::playlist_item_key,
                |entry| mapping::playlist::map_playlist_item(&entry),
            )
            .await?;
            // Each track's position in this fetch, before our own block/clean filter or
            // the owner's sort choice touch the list — what `remove_track_from_playlist`
            // must send TIDAL instead of a screen row's index. Assigned here rather than
            // left to a video-aware raw count: a video entry between two tracks still
            // shifts a later removal by one, which needs threading a position through
            // `paging::paginate` itself (every one of its seven callers) to fix, and no
            // playlist in practice reported here has mixed videos into it yet.
            let tracks: Vec<_> = paged
                .items
                .into_iter()
                .enumerate()
                .map(|(position, mut track)| {
                    track.meta.playlist_position = Some(position as u64);
                    track
                })
                .collect();

            // `response.number_of_tracks` is the playlist header's own count (what the
            // owner sees as e.g. "105 tracks"). A gap no bigger than `paged.skipped`
            // (entries we knowingly dropped, e.g. videos, which the header counts
            // separately) is expected; a bigger one means TIDAL hid real tracks.
            let header_count = response.number_of_tracks;
            let received = tracks.len() as u64;
            let diff = header_count.abs_diff(received);
            if diff > u64::from(paged.skipped) {
                tracing::warn!(
                    playlist_id = %playlist_id,
                    header_count,
                    received,
                    skipped = paged.skipped,
                    "tidal get_playlist_items: track count does not match the playlist header"
                );
            }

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
