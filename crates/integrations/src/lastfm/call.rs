use std::time::Duration;

use reqwest::blocking::Client;

use crate::lastfm::credentials::Credentials;
use crate::lastfm::error_code::classify_error_code;
use crate::lastfm::sign::signature;
use crate::scrobble::ScrobbleError;

/// One blocking HTTP client for both the auth flow and the scrobbler.
pub(crate) fn http_client(timeout_secs: u64) -> Result<Client, ScrobbleError> {
    Client::builder()
        .timeout(Duration::from_secs(timeout_secs.max(1)))
        .user_agent(concat!("Dunlin/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|err| ScrobbleError::Transient(err.to_string()))
}

/// Signs and posts a form-encoded Last.fm call, and turns its body into either the JSON
/// value or a `ScrobbleError`.
///
/// Every call carries `api_key`, the signature over all signed parameters, and
/// `format=json` (which is deliberately not signed). `session_key` is added as `sk` for
/// the calls that need a user.
pub(crate) fn post_signed(
    http: &Client,
    api_url: &str,
    credentials: &Credentials,
    session_key: Option<&str>,
    mut params: Vec<(String, String)>,
) -> Result<serde_json::Value, ScrobbleError> {
    params.push(("api_key".to_string(), credentials.api_key().to_string()));
    if let Some(key) = session_key {
        params.push(("sk".to_string(), key.to_string()));
    }
    let api_sig = signature(&params, credentials.api_secret());
    params.push(("api_sig".to_string(), api_sig));
    params.push(("format".to_string(), "json".to_string()));

    let response = http
        .post(api_url)
        .form(&params)
        .send()
        .map_err(|err| ScrobbleError::Transient(err.without_url().to_string()))?;
    let status = response.status();
    let text = response
        .text()
        .map_err(|err| ScrobbleError::Transient(err.to_string()))?;

    // Last.fm reports its own errors in the body, with an HTTP status that also carries
    // the error (403 for a bad session, say), so the body is authoritative.
    let body: serde_json::Value = match serde_json::from_str(&text) {
        Ok(body) => body,
        Err(_) if status.is_server_error() => {
            return Err(ScrobbleError::Transient(format!("{status}")));
        }
        Err(err) => return Err(ScrobbleError::Rejected(format!("unreadable reply: {err}"))),
    };
    if let Some(code) = body.get("error").and_then(serde_json::Value::as_u64) {
        let message = body
            .get("message")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default();
        return Err(classify_error_code(code as u32, message));
    }
    if !status.is_success() {
        return Err(ScrobbleError::Transient(format!("{status}")));
    }
    Ok(body)
}
