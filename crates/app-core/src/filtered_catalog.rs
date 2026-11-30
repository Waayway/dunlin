use std::sync::Arc;

use crate::{
    AlbumDetail, AlbumId, ArtistDetail, ArtistId, BoxFuture, Catalog, CoreError, FilterState,
    HomeSection, PlaylistDetail, PlaylistId, SearchResults, Track,
};

/// Any [`Catalog`] with the user's [`CatalogFilter`](crate::CatalogFilter) applied to
/// everything it returns: blocked artists and tracks removed, the clean edition chosen
/// when the setting asks for it.
///
/// A decorator rather than a rule inside `TidalCatalog`, so the filter applies to the
/// fakes (and so to the screenshots) exactly as it does to the real catalog, and so the
/// radio and queue-suggestion work can wrap its own candidate source the same way.
pub struct FilteredCatalog {
    inner: Arc<dyn Catalog>,
    filter: Arc<FilterState>,
}

impl FilteredCatalog {
    pub fn new(inner: Arc<dyn Catalog>, filter: Arc<FilterState>) -> Self {
        Self { inner, filter }
    }

    /// The wrapped catalog as the trait object `Services` holds. Always wrapped, never
    /// conditionally: the filter is live, so a user who has blocked nothing today must
    /// still get filtering the moment they block something.
    pub fn wrap(inner: Arc<dyn Catalog>, filter: Arc<FilterState>) -> Arc<dyn Catalog> {
        Arc::new(Self::new(inner, filter))
    }
}

impl Catalog for FilteredCatalog {
    fn search(&self, query: String) -> BoxFuture<'_, Result<SearchResults, CoreError>> {
        let inner = self.inner.clone();
        let filter = self.filter.clone();
        Box::pin(async move {
            let results = inner.search(query).await?;
            let filter = filter.current();
            Ok(SearchResults {
                tracks: filter.tracks(results.tracks),
                albums: filter.albums(results.albums),
                artists: filter.artists(results.artists),
            })
        })
    }

    /// The album itself is still returned when its artist is blocked (the page may have
    /// been opened from a link or from history); its tracks are not.
    fn album(&self, id: AlbumId) -> BoxFuture<'_, Result<AlbumDetail, CoreError>> {
        let inner = self.inner.clone();
        let filter = self.filter.clone();
        Box::pin(async move {
            let detail = inner.album(id).await?;
            Ok(AlbumDetail {
                album: detail.album,
                tracks: filter.current().tracks(detail.tracks),
            })
        })
    }

    fn artist(&self, id: ArtistId) -> BoxFuture<'_, Result<ArtistDetail, CoreError>> {
        let inner = self.inner.clone();
        let filter = self.filter.clone();
        Box::pin(async move {
            let detail = inner.artist(id).await?;
            let filter = filter.current();
            Ok(ArtistDetail {
                artist: detail.artist,
                albums: filter.albums(detail.albums),
                top_tracks: filter.tracks(detail.top_tracks),
            })
        })
    }

    fn playlist(&self, id: PlaylistId) -> BoxFuture<'_, Result<PlaylistDetail, CoreError>> {
        let inner = self.inner.clone();
        let filter = self.filter.clone();
        Box::pin(async move {
            let detail = inner.playlist(id).await?;
            Ok(PlaylistDetail {
                playlist: detail.playlist,
                tracks: filter.current().tracks(detail.tracks),
            })
        })
    }

    fn home(&self) -> BoxFuture<'_, Result<Vec<HomeSection>, CoreError>> {
        let inner = self.inner.clone();
        let filter = self.filter.clone();
        Box::pin(async move {
            let sections = inner.home().await?;
            Ok(filter.current().home(sections))
        })
    }

    /// Filtered too: a mosaic must not show the cover of a blocked artist's track.
    fn playlist_preview_tracks(
        &self,
        id: PlaylistId,
    ) -> BoxFuture<'_, Result<Vec<Track>, CoreError>> {
        let inner = self.inner.clone();
        let filter = self.filter.clone();
        Box::pin(async move {
            let tracks = inner.playlist_preview_tracks(id).await?;
            Ok(filter.current().tracks(tracks))
        })
    }
}
