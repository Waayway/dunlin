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

    use crate::status_message::status_failure_text;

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
        // Any other HTTP status: keep the status and the body, drop the URL. The URL
        // `tidlers` prints carries the signed-in user's id and the query string
        // (`status_message::status_failure_text`), and this text is what the UI shows and
        // logs. `..` is deliberate, not laziness.
        TidalError::RequestClient(RequestClientError::StatusCode {
            status,
            body_snippet,
            ..
        }) => app_core::CoreError::Other(status_failure_text(
            status.as_u16(),
            status.canonical_reason(),
            &body_snippet,
        )),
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
mod classify_tests {
    use super::classify_tidal_error;

    /// The shape `tidlers` produces for a rejected favorite write: the URL it carries
    /// has the signed-in user's id in its path and a country code in its query.
    fn favorite_write_error(status: u16) -> tidlers::TidalError {
        tidlers::TidalError::RequestClient(tidlers::requests::RequestClientError::StatusCode {
            status: reqwest::StatusCode::from_u16(status).expect("a valid status"),
            url: "https://api.tidal.com/v1/users/185273944/favorites/tracks?countryCode=NL"
                .to_string(),
            body_snippet: r#"{"status":403,"subStatus":4006,"userMessage":"not allowed"}"#
                .to_string(),
        })
    }

    #[test]
    fn a_rejected_write_keeps_the_status_and_tidals_own_message() {
        let message = classify_tidal_error(favorite_write_error(403)).to_string();
        assert!(message.contains("HTTP 403 Forbidden"), "{message}");
        assert!(message.contains("not allowed"), "{message}");
    }

    #[test]
    fn a_rejected_write_never_carries_the_user_id_or_the_query() {
        let message = classify_tidal_error(favorite_write_error(403)).to_string();
        assert!(!message.contains("185273944"), "{message}");
        assert!(!message.contains("countryCode"), "{message}");
        assert!(!message.contains("api.tidal.com"), "{message}");
    }

    #[test]
    fn a_401_still_classifies_as_unauthorized() {
        assert!(matches!(
            classify_tidal_error(favorite_write_error(401)),
            app_core::CoreError::Unauthorized(_)
        ));
    }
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
