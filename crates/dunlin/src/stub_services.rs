//! Placeholder `Catalog`/`Library`/`Player` for real mode until phase 1b wires up real
//! data. Every call reports "not available yet"; pages render that message instead of
//! calling into these (see `app_ui::pages::home`), so these mostly exist to satisfy
//! `Services`' trait-object fields.

use app_core::{
    AlbumDetail, AlbumId, Artist, ArtistDetail, ArtistId, Catalog, CoreError, HomeSection, Library,
    Player, PlayerState, Playlist, PlaylistDetail, PlaylistId, SearchResults, Track, TrackDuration,
    TrackId,
};

fn not_available<T>() -> Result<T, CoreError> {
    Err(CoreError::Unavailable(
        "not available yet — phase 1b adds real data".to_string(),
    ))
}

pub struct NotAvailableCatalog;

impl Catalog for NotAvailableCatalog {
    fn search(&self, _query: String) -> app_core::BoxFuture<'_, Result<SearchResults, CoreError>> {
        Box::pin(async move { not_available() })
    }

    fn album(&self, _id: AlbumId) -> app_core::BoxFuture<'_, Result<AlbumDetail, CoreError>> {
        Box::pin(async move { not_available() })
    }

    fn artist(&self, _id: ArtistId) -> app_core::BoxFuture<'_, Result<ArtistDetail, CoreError>> {
        Box::pin(async move { not_available() })
    }

    fn playlist(
        &self,
        _id: PlaylistId,
    ) -> app_core::BoxFuture<'_, Result<PlaylistDetail, CoreError>> {
        Box::pin(async move { not_available() })
    }

    fn home(&self) -> app_core::BoxFuture<'_, Result<Vec<HomeSection>, CoreError>> {
        Box::pin(async move { not_available() })
    }
}

pub struct NotAvailableLibrary;

impl Library for NotAvailableLibrary {
    fn favorite_tracks(&self) -> app_core::BoxFuture<'_, Result<Vec<Track>, CoreError>> {
        Box::pin(async move { not_available() })
    }

    fn favorite_albums(&self) -> app_core::BoxFuture<'_, Result<Vec<app_core::Album>, CoreError>> {
        Box::pin(async move { not_available() })
    }

    fn favorite_artists(&self) -> app_core::BoxFuture<'_, Result<Vec<Artist>, CoreError>> {
        Box::pin(async move { not_available() })
    }

    fn playlists(&self) -> app_core::BoxFuture<'_, Result<Vec<Playlist>, CoreError>> {
        Box::pin(async move { Ok(Vec::new()) })
    }

    fn add_favorite_track(&self, _id: TrackId) -> app_core::BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move { not_available() })
    }

    fn remove_favorite_track(
        &self,
        _id: TrackId,
    ) -> app_core::BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move { not_available() })
    }
}

pub struct NotAvailablePlayer;

impl Player for NotAvailablePlayer {
    fn load_queue(
        &self,
        _tracks: Vec<Track>,
        _start_index: usize,
    ) -> app_core::BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move { not_available() })
    }

    fn play(&self) -> app_core::BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move { not_available() })
    }

    fn pause(&self) -> app_core::BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move { not_available() })
    }

    fn next(&self) -> app_core::BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move { not_available() })
    }

    fn previous(&self) -> app_core::BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move { not_available() })
    }

    fn seek(&self, _position: TrackDuration) -> app_core::BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move { not_available() })
    }

    fn set_volume(&self, _volume: f32) -> app_core::BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move { not_available() })
    }

    fn state(&self) -> PlayerState {
        PlayerState::default()
    }

    fn subscribe(&self) -> std::sync::mpsc::Receiver<PlayerState> {
        std::sync::mpsc::channel().1
    }
}
