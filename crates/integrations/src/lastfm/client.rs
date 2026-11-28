use reqwest::blocking::Client;

use crate::lastfm::call::{http_client, post_signed};
use crate::lastfm::config::LastfmConfig;
use crate::lastfm::credentials::Credentials;
use crate::lastfm::params::{now_playing_params, scrobble_params};
use crate::scrobble::{Listen, ListenInfo, ScrobbleError, Scrobbler};

/// The documented maximum number of scrobbles in one `track.scrobble` call.
const MAX_BATCH: usize = 50;
const SERVICE: &str = "Last.fm";

/// A blocking Last.fm scrobbler. Runs on the scrobble worker thread and never retries by
/// itself: the shared queue owns the backoff, so a `NeedsReauth` keeps the listens until
/// the user authorises again.
pub struct LastfmClient {
    http: Client,
    api_url: String,
    credentials: Credentials,
    session_key: String,
}

/// Written by hand: the session key is a secret.
impl std::fmt::Debug for LastfmClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LastfmClient")
            .field("api_url", &self.api_url)
            .field("credentials", &self.credentials)
            .field("session_key", &"<redacted>")
            .finish()
    }
}

impl LastfmClient {
    /// Without a session key the user has not authorised yet: `NotConfigured`, not an error
    /// the app should show as a failure.
    pub fn new(
        config: &LastfmConfig,
        credentials: Credentials,
        session_key: &str,
    ) -> Result<Self, ScrobbleError> {
        if session_key.trim().is_empty() {
            return Err(ScrobbleError::NotConfigured(SERVICE));
        }
        Ok(Self {
            http: http_client(config.timeout_secs)?,
            api_url: config.api_url.clone(),
            credentials,
            session_key: session_key.trim().to_string(),
        })
    }

    fn call(&self, params: Vec<(String, String)>) -> Result<(), ScrobbleError> {
        post_signed(
            &self.http,
            &self.api_url,
            &self.credentials,
            Some(&self.session_key),
            params,
        )
        .map(|_| ())
    }
}

impl Scrobbler for LastfmClient {
    fn name(&self) -> &'static str {
        SERVICE
    }

    fn batch_size(&self) -> usize {
        MAX_BATCH
    }

    fn now_playing(&self, info: &ListenInfo) -> Result<(), ScrobbleError> {
        self.call(now_playing_params(info))
    }

    fn submit(&self, listens: &[Listen]) -> Result<(), ScrobbleError> {
        if listens.is_empty() {
            return Ok(());
        }
        let batch = &listens[..listens.len().min(MAX_BATCH)];
        self.call(scrobble_params(batch))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http_testing::{Canned, FakeServer};

    const ACCEPTED: &str = r#"{"scrobbles": {"@attr": {"accepted": 1, "ignored": 0}}}"#;

    fn client(server: &FakeServer) -> LastfmClient {
        let config = LastfmConfig {
            enabled: true,
            api_url: server.base_url().to_string(),
            timeout_secs: 5,
        };
        LastfmClient::new(&config, Credentials::new("KEY", "secret"), "a-session-key").unwrap()
    }

    fn listen(started_at: u64) -> Listen {
        Listen::new(
            ListenInfo::from_track(&app_fakes::build_tracks().swap_remove(0)),
            started_at,
        )
    }

    fn value(body: &str, name: &str) -> Option<String> {
        body.split('&')
            .filter_map(|pair| pair.split_once('='))
            .find(|(key, _)| *key == name)
            .map(|(_, value)| value.to_string())
    }

    #[test]
    fn without_a_session_key_the_client_is_not_configured() {
        let config = LastfmConfig::default();
        assert_eq!(
            LastfmClient::new(&config, Credentials::new("KEY", "secret"), "").unwrap_err(),
            ScrobbleError::NotConfigured("Last.fm")
        );
    }

    #[test]
    fn a_scrobble_is_posted_signed_with_the_session_key() {
        let server = FakeServer::start(vec![Canned::ok(ACCEPTED)]);
        let client = client(&server);
        client.submit(&[listen(1_700_000_000)]).unwrap();

        let request = &server.requests()[0];
        assert_eq!(request.method(), "POST");
        assert_eq!(
            value(&request.body, "method").as_deref(),
            Some("track.scrobble")
        );
        assert_eq!(value(&request.body, "sk").as_deref(), Some("a-session-key"));
        assert_eq!(value(&request.body, "api_key").as_deref(), Some("KEY"));
        assert_eq!(
            value(&request.body, "timestamp%5B0%5D").as_deref(),
            Some("1700000000")
        );
        assert_eq!(
            value(&request.body, "api_sig").map(|sig| sig.len()),
            Some(32)
        );
        assert!(!request.body.contains("secret"), "{}", request.body);
    }

    #[test]
    fn now_playing_uses_the_update_now_playing_method() {
        let server = FakeServer::start(vec![Canned::ok(r#"{"nowplaying": {}}"#)]);
        let client = client(&server);
        client.now_playing(&listen(0).info).unwrap();
        assert_eq!(
            value(&server.requests()[0].body, "method").as_deref(),
            Some("track.updateNowPlaying")
        );
    }

    #[test]
    fn a_batch_goes_out_in_one_request() {
        let server = FakeServer::start(vec![Canned::ok(ACCEPTED)]);
        let client = client(&server);
        let listens: Vec<Listen> = (0..3).map(|index| listen(1_700_000_000 + index)).collect();
        client.submit(&listens).unwrap();

        assert_eq!(server.requests().len(), 1);
        let body = &server.requests()[0].body;
        assert!(value(body, "timestamp%5B2%5D").is_some(), "{body}");
    }

    #[test]
    fn the_batch_size_is_the_documented_fifty() {
        let server = FakeServer::start(vec![Canned::ok(ACCEPTED)]);
        let client = client(&server);
        assert_eq!(client.batch_size(), 50);

        // More than 50 at once: only the first 50 are sent, the rest stay queued.
        let listens: Vec<Listen> = (0..60).map(|index| listen(1_700_000_000 + index)).collect();
        client.submit(&listens).unwrap();
        let body = &server.requests()[0].body;
        assert!(value(body, "timestamp%5B49%5D").is_some(), "{body}");
        assert!(value(body, "timestamp%5B50%5D").is_none(), "{body}");
    }

    #[test]
    fn an_empty_batch_sends_nothing() {
        let server = FakeServer::start(vec![]);
        let client = client(&server);
        client.submit(&[]).unwrap();
        assert!(server.requests().is_empty());
    }

    #[test]
    fn an_invalid_session_asks_for_reauthorisation() {
        let server = FakeServer::start(vec![Canned::json(
            403,
            "Forbidden",
            r#"{"error": 9, "message": "Invalid session key - Please re-authenticate"}"#,
        )]);
        let client = client(&server);
        assert_eq!(
            client.submit(&[listen(1)]).unwrap_err(),
            ScrobbleError::NeedsReauth
        );
    }

    #[test]
    fn the_rate_limit_is_reported_as_one() {
        let server = FakeServer::start(vec![Canned::json(
            429,
            "Too Many Requests",
            r#"{"error": 29, "message": "Rate limit exceeded"}"#,
        )]);
        let client = client(&server);
        assert_eq!(
            client.submit(&[listen(1)]).unwrap_err(),
            ScrobbleError::RateLimited { retry_after: None }
        );
    }

    #[test]
    fn the_service_being_offline_keeps_the_listen() {
        let server = FakeServer::start(vec![Canned::json(
            200,
            "OK",
            r#"{"error": 11, "message": "Service Offline"}"#,
        )]);
        let client = client(&server);
        let err = client.submit(&[listen(1)]).unwrap_err();
        assert!(!err.is_permanent(), "{err}");
    }

    #[test]
    fn a_timeout_is_transient() {
        let server = FakeServer::start(vec![
            Canned::ok(ACCEPTED).after(std::time::Duration::from_secs(5)),
        ]);
        let config = LastfmConfig {
            enabled: true,
            api_url: server.base_url().to_string(),
            timeout_secs: 1,
        };
        let client =
            LastfmClient::new(&config, Credentials::new("KEY", "secret"), "a-session-key").unwrap();
        let err = client.submit(&[listen(1)]).unwrap_err();
        assert!(matches!(err, ScrobbleError::Transient(_)), "{err}");
    }

    #[test]
    fn a_body_that_is_not_json_is_rejected_rather_than_retried_forever() {
        let server = FakeServer::start(vec![Canned::json(200, "OK", "<lfm status=\"ok\"/>")]);
        let client = client(&server);
        assert!(client.submit(&[listen(1)]).unwrap_err().is_permanent());
    }

    #[test]
    fn debug_output_never_contains_the_session_key_or_the_secret() {
        let config = LastfmConfig::default();
        let client = LastfmClient::new(
            &config,
            Credentials::new("KEY", "the-api-secret-value"),
            "the-session-key-value",
        )
        .unwrap();
        let text = format!("{client:?}");
        assert!(!text.contains("the-session-key-value"), "{text}");
        assert!(!text.contains("the-api-secret-value"), "{text}");
        assert!(text.contains("KEY"), "{text}");
    }
}
