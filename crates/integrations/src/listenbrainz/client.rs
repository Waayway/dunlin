use std::time::Duration;

use reqwest::blocking::{Client, Response};
use reqwest::{StatusCode, header};

use crate::listenbrainz::config::ListenBrainzConfig;
use crate::listenbrainz::payload::{now_playing_body, single_listens_body};
use crate::scrobble::{Listen, ListenInfo, ScrobbleError, Scrobbler};

const SUBMIT_PATH: &str = "/1/submit-listens";
const VALIDATE_PATH: &str = "/1/validate-token";
const SERVICE: &str = "ListenBrainz";

/// A blocking ListenBrainz client. Runs on the scrobble worker thread; never retries by
/// itself (the queue owns the backoff).
pub struct ListenBrainzClient {
    http: Client,
    base_url: String,
    token: String,
}

/// Written by hand so that the token can never reach a log or a panic message.
impl std::fmt::Debug for ListenBrainzClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ListenBrainzClient")
            .field("base_url", &self.base_url)
            .field("token", &"<redacted>")
            .finish()
    }
}

impl ListenBrainzClient {
    /// Fails with `NotConfigured` when the user has no token stored yet, which is the
    /// normal state for a fresh install.
    pub fn new(config: &ListenBrainzConfig, token: &str) -> Result<Self, ScrobbleError> {
        if token.trim().is_empty() {
            return Err(ScrobbleError::NotConfigured(SERVICE));
        }
        let http = Client::builder()
            .timeout(Duration::from_secs(config.timeout_secs.max(1)))
            .user_agent(concat!("Dunlin/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|err| ScrobbleError::Transient(err.to_string()))?;
        Ok(Self {
            http,
            base_url: config.base_url.trim_end_matches('/').to_string(),
            token: token.trim().to_string(),
        })
    }

    /// `GET /1/validate-token`: tells the user whether the token they pasted works, and
    /// returns the account name it belongs to.
    pub fn validate_token(&self) -> Result<String, ScrobbleError> {
        let response = self
            .http
            .get(format!("{}{VALIDATE_PATH}", self.base_url))
            .header(header::AUTHORIZATION, self.authorization())
            .send()
            .map_err(transport_error)?;
        let response = self.check(response)?;
        let text = response
            .text()
            .map_err(|err| ScrobbleError::Transient(err.to_string()))?;
        let body: serde_json::Value =
            serde_json::from_str(&text).map_err(|err| ScrobbleError::Transient(err.to_string()))?;
        if body.get("valid").and_then(serde_json::Value::as_bool) != Some(true) {
            return Err(ScrobbleError::NeedsReauth);
        }
        Ok(body
            .get("user_name")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_string())
    }

    fn authorization(&self) -> String {
        format!("Token {}", self.token)
    }

    fn post(&self, body: &impl serde::Serialize) -> Result<(), ScrobbleError> {
        let text =
            serde_json::to_string(body).map_err(|err| ScrobbleError::Rejected(err.to_string()))?;
        let response = self
            .http
            .post(format!("{}{SUBMIT_PATH}", self.base_url))
            .header(header::AUTHORIZATION, self.authorization())
            .header(header::CONTENT_TYPE, "application/json")
            .body(text)
            .send()
            .map_err(transport_error)?;
        self.check(response).map(|_| ())
    }

    /// Maps a response to our error vocabulary. Nothing here logs the token.
    fn check(&self, response: Response) -> Result<Response, ScrobbleError> {
        let status = response.status();
        if status.is_success() {
            return Ok(response);
        }
        match status {
            StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => Err(ScrobbleError::NeedsReauth),
            StatusCode::TOO_MANY_REQUESTS => Err(ScrobbleError::RateLimited {
                retry_after: retry_after(&response),
            }),
            StatusCode::BAD_REQUEST => Err(ScrobbleError::Rejected(describe(response))),
            other if other.is_server_error() => Err(ScrobbleError::Transient(describe(response))),
            _ => Err(ScrobbleError::Transient(describe(response))),
        }
    }
}

impl Scrobbler for ListenBrainzClient {
    fn name(&self) -> &'static str {
        SERVICE
    }

    fn batch_size(&self) -> usize {
        // The API also accepts `import` with many listens, but `single` is what a live
        // player sends, one listen per request.
        1
    }

    fn now_playing(&self, info: &ListenInfo) -> Result<(), ScrobbleError> {
        self.post(&now_playing_body(info))
    }

    fn submit(&self, listens: &[Listen]) -> Result<(), ScrobbleError> {
        if listens.is_empty() {
            return Ok(());
        }
        self.post(&single_listens_body(listens))
    }
}

fn retry_after(response: &Response) -> Option<Duration> {
    response
        .headers()
        .get(header::RETRY_AFTER)?
        .to_str()
        .ok()?
        .trim()
        .parse::<u64>()
        .ok()
        .map(Duration::from_secs)
}

/// The service's own message, truncated: it goes into a log, and a huge HTML error page is
/// not worth keeping.
fn describe(response: Response) -> String {
    let status = response.status();
    let body = response.text().unwrap_or_default();
    let body: String = body.chars().take(200).collect();
    format!("{status}: {}", body.trim())
}

fn transport_error(err: reqwest::Error) -> ScrobbleError {
    ScrobbleError::Transient(err.without_url().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http_testing::{Canned, FakeServer};

    fn config(server: &FakeServer) -> ListenBrainzConfig {
        ListenBrainzConfig {
            enabled: true,
            base_url: server.base_url().to_string(),
            timeout_secs: 5,
        }
    }

    fn client(server: &FakeServer) -> ListenBrainzClient {
        ListenBrainzClient::new(&config(server), "a-user-token").unwrap()
    }

    fn listen() -> Listen {
        Listen::new(
            ListenInfo::from_track(&app_fakes::build_tracks().swap_remove(0)),
            1_700_000_000,
        )
    }

    #[test]
    fn without_a_token_the_client_reports_not_configured() {
        let config = ListenBrainzConfig::default();
        assert_eq!(
            ListenBrainzClient::new(&config, "   ").unwrap_err(),
            ScrobbleError::NotConfigured("ListenBrainz")
        );
    }

    #[test]
    fn a_submitted_listen_is_posted_with_the_token_and_the_single_type() {
        let server = FakeServer::start(vec![Canned::ok(r#"{"status": "ok"}"#)]);
        let client = client(&server);
        client.submit(&[listen()]).unwrap();

        let requests = server.requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].method(), "POST");
        assert_eq!(requests[0].path(), "/1/submit-listens");
        assert_eq!(
            requests[0].header("authorization"),
            Some("Token a-user-token")
        );
        let body: serde_json::Value = serde_json::from_str(&requests[0].body).unwrap();
        assert_eq!(body["listen_type"], "single");
        assert_eq!(body["payload"][0]["listened_at"], 1_700_000_000u64);
    }

    #[test]
    fn now_playing_uses_the_playing_now_type() {
        let server = FakeServer::start(vec![Canned::ok(r#"{"status": "ok"}"#)]);
        let client = client(&server);
        client.now_playing(&listen().info).unwrap();

        let body: serde_json::Value = serde_json::from_str(&server.requests()[0].body).unwrap();
        assert_eq!(body["listen_type"], "playing_now");
        assert!(body["payload"][0]["listened_at"].is_null());
    }

    #[test]
    fn an_empty_batch_sends_nothing() {
        let server = FakeServer::start(vec![]);
        let client = client(&server);
        client.submit(&[]).unwrap();
        assert!(server.requests().is_empty());
    }

    #[test]
    fn a_401_needs_reauthorisation() {
        let server = FakeServer::start(vec![Canned::json(
            401,
            "Unauthorized",
            r#"{"code": 401, "error": "Invalid authorization token."}"#,
        )]);
        let client = client(&server);
        assert_eq!(
            client.submit(&[listen()]).unwrap_err(),
            ScrobbleError::NeedsReauth
        );
    }

    #[test]
    fn a_429_reports_the_retry_after_the_service_asked_for() {
        let server = FakeServer::start(vec![
            Canned::json(429, "Too Many Requests", r#"{"code": 429}"#)
                .with_header("Retry-After", "42"),
        ]);
        let client = client(&server);
        assert_eq!(
            client.submit(&[listen()]).unwrap_err(),
            ScrobbleError::RateLimited {
                retry_after: Some(Duration::from_secs(42))
            }
        );
    }

    #[test]
    fn a_429_without_a_retry_after_is_still_a_rate_limit() {
        let server = FakeServer::start(vec![Canned::json(429, "Too Many Requests", "{}")]);
        let client = client(&server);
        assert_eq!(
            client.submit(&[listen()]).unwrap_err(),
            ScrobbleError::RateLimited { retry_after: None }
        );
    }

    #[test]
    fn a_400_is_a_permanent_rejection() {
        let server = FakeServer::start(vec![Canned::json(
            400,
            "Bad Request",
            r#"{"code": 400, "error": "Invalid JSON"}"#,
        )]);
        let client = client(&server);
        let err = client.submit(&[listen()]).unwrap_err();
        assert!(err.is_permanent(), "{err}");
    }

    #[test]
    fn a_500_is_transient() {
        let server = FakeServer::start(vec![Canned::json(500, "Server Error", "boom")]);
        let client = client(&server);
        let err = client.submit(&[listen()]).unwrap_err();
        assert!(!err.is_permanent(), "{err}");
        assert!(matches!(err, ScrobbleError::Transient(_)));
    }

    #[test]
    fn a_timeout_is_transient() {
        let server = FakeServer::start(vec![Canned::ok("{}").after(Duration::from_secs(5))]);
        let config = ListenBrainzConfig {
            timeout_secs: 1,
            ..config(&server)
        };
        let client = ListenBrainzClient::new(&config, "a-user-token").unwrap();
        let err = client.submit(&[listen()]).unwrap_err();
        assert!(matches!(err, ScrobbleError::Transient(_)), "{err}");
    }

    #[test]
    fn a_connection_refused_is_transient() {
        // Port 1 on loopback: nothing listens there.
        let config = ListenBrainzConfig {
            base_url: "http://127.0.0.1:1".to_string(),
            timeout_secs: 5,
            enabled: true,
        };
        let client = ListenBrainzClient::new(&config, "token").unwrap();
        let err = client.submit(&[listen()]).unwrap_err();
        assert!(matches!(err, ScrobbleError::Transient(_)), "{err}");
    }

    #[test]
    fn a_valid_token_returns_the_account_name() {
        let server = FakeServer::start(vec![Canned::ok(
            r#"{"code": 200, "message": "Token valid.", "user_name": "dunlin-user", "valid": true}"#,
        )]);
        let client = client(&server);
        assert_eq!(client.validate_token().unwrap(), "dunlin-user");
        assert_eq!(server.requests()[0].path(), "/1/validate-token");
        assert_eq!(server.requests()[0].method(), "GET");
    }

    #[test]
    fn an_invalid_token_needs_reauthorisation() {
        let server = FakeServer::start(vec![Canned::ok(
            r#"{"code": 200, "message": "Token invalid.", "valid": false}"#,
        )]);
        let client = client(&server);
        assert_eq!(
            client.validate_token().unwrap_err(),
            ScrobbleError::NeedsReauth
        );
    }

    #[test]
    fn a_trailing_slash_in_the_base_url_does_not_double_up() {
        let server = FakeServer::start(vec![Canned::ok("{}")]);
        let config = ListenBrainzConfig {
            base_url: format!("{}/", server.base_url()),
            ..config(&server)
        };
        let client = ListenBrainzClient::new(&config, "token").unwrap();
        client.submit(&[listen()]).unwrap();
        assert_eq!(server.requests()[0].path(), "/1/submit-listens");
    }
}
