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
        | TidalError::Request(_) => app_core::CoreError::Network(error_chain(&err)),
        other => app_core::CoreError::Other(error_chain(&other)),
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

/// An error and every error beneath it, `outer <- cause <- root cause`.
///
/// `reqwest::Error`'s own `Display` is just "error sending request": the part that tells a
/// certificate problem from a name-lookup failure from a refused socket is in `source()`.
/// Flattening a `tidlers` error with `to_string()` threw that part away, so a failed sign-in on
/// a phone said only "failed to do request". Keep the chain wherever an error becomes text.
pub(crate) fn error_chain(error: &dyn std::error::Error) -> String {
    let mut text = error.to_string();
    let mut next = error.source();
    while let Some(source) = next {
        let layer = source.to_string();
        // Some libraries repeat their cause in their own message; do not print it twice.
        if !text.ends_with(&layer) {
            text.push_str(" <- ");
            text.push_str(&layer);
        }
        next = source.source();
    }
    text
}

#[cfg(test)]
mod chain_tests {
    use super::error_chain;

    #[derive(Debug, thiserror::Error)]
    #[error("the socket was refused")]
    struct Root;

    #[derive(Debug, thiserror::Error)]
    #[error("error sending request")]
    struct Middle(#[source] Root);

    #[derive(Debug, thiserror::Error)]
    #[error("failed to do request")]
    struct Outer(#[source] Middle);

    #[test]
    fn every_layer_of_the_cause_is_kept_in_order() {
        assert_eq!(
            error_chain(&Outer(Middle(Root))),
            "failed to do request <- error sending request <- the socket was refused"
        );
    }

    #[test]
    fn an_error_without_a_cause_is_just_its_message() {
        assert_eq!(error_chain(&Root), "the socket was refused");
    }

    #[test]
    fn a_cause_already_repeated_in_the_message_is_not_printed_twice() {
        #[derive(Debug, thiserror::Error)]
        #[error("connect failed: the socket was refused")]
        struct Echo(#[source] Root);
        assert_eq!(
            error_chain(&Echo(Root)),
            "connect failed: the socket was refused"
        );
    }
}
