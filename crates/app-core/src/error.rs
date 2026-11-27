use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("not found: {0}")]
    NotFound(String),
    #[error("not signed in: {0}")]
    Unauthorized(String),
    #[error("network error: {0}")]
    Network(String),
    #[error("unavailable: {0}")]
    Unavailable(String),
    #[error("not available in your region: {0}")]
    GeoBlocked(String),
    #[error("requires a different subscription: {0}")]
    SubscriptionRequired(String),
    #[error("{0}")]
    Other(String),
}
