use dunlin_core::FacadeError;
use thiserror::Error;

/// Everything that can come back instead of an answer.
///
/// A mirror of [`dunlin_core::FacadeError`] rather than a re-export: the facade crate
/// carries no `uniffi` dependency (that is the point of the split), and an error is the
/// one type where the FFI wants a shape of its own anyway — every variant's
/// `Display` is the message the UI shows, which is what
/// `BackendResult.Failed(message)` is built from.
#[derive(Debug, Clone, PartialEq, Eq, Error, uniffi::Error)]
#[uniffi(flat_error)]
pub enum DunlinError {
    #[error("{message}")]
    NotFound { message: String },
    #[error("{message}")]
    NotSignedIn { message: String },
    #[error("{message}")]
    Network { message: String },
    #[error("{message}")]
    Unavailable { message: String },
    #[error("{message}")]
    GeoBlocked { message: String },
    #[error("{message}")]
    SubscriptionRequired { message: String },
    /// Decision D4: a track TIDAL labelled AI-generated, while AI tracks are off. Its
    /// own variant so a shell can offer the setting instead of only apologising.
    #[error("{message}")]
    AiTrackBlocked { message: String },
    #[error("{message}")]
    TrackBlocked { message: String },
    /// A track id the facade never handed out — see `dunlin_core`'s track cache.
    #[error("{message}")]
    TrackNotLoaded { message: String },
    #[error("{message}")]
    NothingPlayable { message: String },
    #[error("{message}")]
    NoQueueEntry { message: String },
    #[error("{message}")]
    Settings { message: String },
    #[error("{message}")]
    Secret { message: String },
    #[error("{message}")]
    Other { message: String },
}

impl From<FacadeError> for DunlinError {
    fn from(error: FacadeError) -> Self {
        let message = error.to_string();
        match error {
            FacadeError::NotFound { .. } => Self::NotFound { message },
            FacadeError::NotSignedIn { .. } => Self::NotSignedIn { message },
            FacadeError::Network { .. } => Self::Network { message },
            FacadeError::Unavailable { .. } => Self::Unavailable { message },
            FacadeError::GeoBlocked { .. } => Self::GeoBlocked { message },
            FacadeError::SubscriptionRequired { .. } => Self::SubscriptionRequired { message },
            FacadeError::AiTrackBlocked { .. } => Self::AiTrackBlocked { message },
            FacadeError::TrackBlocked { .. } => Self::TrackBlocked { message },
            FacadeError::TrackNotLoaded { .. } => Self::TrackNotLoaded { message },
            FacadeError::NothingPlayable { .. } => Self::NothingPlayable { message },
            FacadeError::NoQueueEntry { .. } => Self::NoQueueEntry { message },
            FacadeError::Settings { .. } => Self::Settings { message },
            FacadeError::Secret { .. } => Self::Secret { message },
            FacadeError::Other { .. } => Self::Other { message },
        }
    }
}
