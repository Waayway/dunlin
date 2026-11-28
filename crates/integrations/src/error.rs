use thiserror::Error;

use crate::mpris::MprisError;

/// What can go wrong while starting or running an integration. Every variant is
/// recoverable from the app's point of view: the integration stays off and the player
/// keeps playing.
#[derive(Debug, Error)]
pub enum IntegrationError {
    #[error("mpris: {0}")]
    Mpris(#[from] MprisError),
    #[error("{0} is not configured")]
    NotConfigured(&'static str),
}
