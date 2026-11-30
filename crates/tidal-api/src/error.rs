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
    #[error("the TIDAL API's HTTPS client could not be built: {0}")]
    Http(#[from] app_http::HttpError),
    #[error("no device-code login in progress")]
    NoPendingDeviceLogin,
}

impl From<TidalApiError> for app_core::CoreError {
    fn from(err: TidalApiError) -> Self {
        app_core::CoreError::Unavailable(err.to_string())
    }
}

/// Maps a `tidlers` error to the richer `CoreError` the catalog/library traits use.
/// 404s get their own bare variant from `tidlers` (mapped straight to `NotFound`);
/// everything else, including a bare 401, arrives wrapped in `RequestClientError`.
pub(crate) fn classify_tidal_error(err: tidlers::TidalError) -> app_core::CoreError {
    use tidlers::TidalError;
    use tidlers::requests::RequestClientError;

    match err {
        TidalError::NotFound => app_core::CoreError::NotFound("resource not found".to_string()),
        TidalError::NotAuthenticated => {
            app_core::CoreError::Unauthorized("not signed in".to_string())
        }
        TidalError::RequestClient(RequestClientError::StatusCode { status, .. })
            if status.as_u16() == 401 =>
        {
            app_core::CoreError::Unauthorized("tidal rejected the access token".to_string())
        }
        TidalError::RequestClient(RequestClientError::RequestError(_))
        | TidalError::RequestClient(RequestClientError::Timeout)
        | TidalError::Request(_) => app_core::CoreError::Network(err.to_string()),
        other => app_core::CoreError::Other(other.to_string()),
    }
}

/// Whether a `tidlers` error means the access token was rejected, so a caller
/// should refresh once (forced) and retry once.
pub(crate) fn is_auth_error(err: &tidlers::TidalError) -> bool {
    use tidlers::TidalError;
    use tidlers::requests::RequestClientError;

    matches!(err, TidalError::NotAuthenticated)
        || matches!(
            err,
            TidalError::RequestClient(RequestClientError::StatusCode { status, .. })
                if status.as_u16() == 401
        )
}
