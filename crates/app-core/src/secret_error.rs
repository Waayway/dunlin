use thiserror::Error;

/// A secret store failure. Never carries the secret itself, so it is safe to log.
#[derive(Debug, Error)]
pub enum SecretError {
    #[error("no secret store is available")]
    Unavailable,
    #[error("secret store failed: {0}")]
    Backend(String),
}
