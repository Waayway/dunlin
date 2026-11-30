use thiserror::Error;

#[derive(Debug, Error)]
pub enum StoreError {
    #[error("keyring error: {0}")]
    Keyring(String),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("could not determine the app data directory")]
    NoAppDataDir,
    /// The platform’s secret store refused. Its own message, never the secret: see
    /// [`crate::SecretSessionStore`], which is the only thing that produces this.
    #[error("secret store error: {0}")]
    Secret(String),
}
