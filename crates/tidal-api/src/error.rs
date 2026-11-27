use thiserror::Error;

/// Every error this crate can produce. `Client` carries `tidlers`' own error as text
/// (never the type itself — nothing outside this crate names `tidlers` types).
#[derive(Debug, Error)]
pub enum TidalApiError {
    #[error("tidal client error: {0}")]
    Client(String),
    #[error("session store error: {0}")]
    Store(#[from] app_store::StoreError),
    #[error("failed to open the system browser: {0}")]
    Browser(String),
    #[error("no device-code login in progress")]
    NoPendingDeviceLogin,
}

impl From<TidalApiError> for app_core::CoreError {
    fn from(err: TidalApiError) -> Self {
        app_core::CoreError::Unavailable(err.to_string())
    }
}
