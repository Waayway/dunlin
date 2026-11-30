use app_core::{CoreError, SecretError};
use thiserror::Error;

/// Everything a [`Core`](crate::Core) call can fail with: a closed set, so a shell can
/// render each case and the FFI can map it onto one typed error enum instead of a
/// stringly-typed panic.
///
/// The `message` of every variant is written to be shown to a user as-is — that is the
/// contract the Android `BackendResult.Failed(message)` relies on.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum FacadeError {
    #[error("not found: {message}")]
    NotFound { message: String },
    #[error("not signed in: {message}")]
    NotSignedIn { message: String },
    #[error("network error: {message}")]
    Network { message: String },
    #[error("unavailable: {message}")]
    Unavailable { message: String },
    #[error("not available in your region: {message}")]
    GeoBlocked { message: String },
    #[error("requires a different subscription: {message}")]
    SubscriptionRequired { message: String },
    /// Decision D4: the track is one TIDAL labelled AI-generated and AI tracks are off.
    /// Its own variant rather than an `Unavailable` so a shell can offer the setting
    /// instead of only apologising.
    #[error("AI tracks are off: turn on to play \u{201c}{title}\u{201d}")]
    AiTrackBlocked { title: String },
    /// The track, or its artist, is on the user's block list.
    #[error("\u{201c}{title}\u{201d} is blocked")]
    TrackBlocked { title: String },
    /// A track id the facade has never handed out. Playback and enqueueing take ids, and
    /// an id is only resolvable once some catalog call has returned the track it names —
    /// see [`Core::play`](crate::Core::play).
    #[error("track {id} is not loaded")]
    TrackNotLoaded { id: String },
    /// Every track the request named was filtered out, so there is nothing to play.
    #[error("nothing playable in {what}")]
    NothingPlayable { what: String },
    /// A queue entry id that does not name a slot in the snapshot it came from.
    #[error("no queue entry {entry_id}")]
    NoQueueEntry { entry_id: String },
    #[error("could not save settings: {message}")]
    Settings { message: String },
    #[error("secret store failed: {message}")]
    Secret { message: String },
    #[error("{message}")]
    Other { message: String },
}

impl From<CoreError> for FacadeError {
    fn from(error: CoreError) -> Self {
        match error {
            CoreError::NotFound(message) => Self::NotFound { message },
            CoreError::Unauthorized(message) => Self::NotSignedIn { message },
            CoreError::Network(message) => Self::Network { message },
            CoreError::Unavailable(message) => Self::Unavailable { message },
            CoreError::GeoBlocked(message) => Self::GeoBlocked { message },
            CoreError::SubscriptionRequired(message) => Self::SubscriptionRequired { message },
            CoreError::Other(message) => Self::Other { message },
        }
    }
}

impl From<SecretError> for FacadeError {
    fn from(error: SecretError) -> Self {
        Self::Secret {
            message: error.to_string(),
        }
    }
}

impl From<app_settings::SettingsError> for FacadeError {
    fn from(error: app_settings::SettingsError) -> Self {
        Self::Settings {
            message: error.to_string(),
        }
    }
}
