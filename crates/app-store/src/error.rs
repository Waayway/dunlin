use thiserror::Error;

#[derive(Debug, Error)]
pub enum StoreError {
    #[error("keyring error: {0}")]
    Keyring(String),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("could not determine the app data directory")]
    NoAppDataDir,
}
