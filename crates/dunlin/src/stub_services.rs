//! Placeholder `Player` for real mode until `audio-engine` lands. Every call reports
//! "not available yet".

use app_core::{CoreError, Player, PlayerState, Track, TrackDuration};

fn not_available<T>() -> Result<T, CoreError> {
    Err(CoreError::Unavailable(
        "not available yet — playback lands in a later phase".to_string(),
    ))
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
