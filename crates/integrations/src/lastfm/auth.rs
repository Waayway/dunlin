use reqwest::blocking::Client;

use crate::lastfm::call::{http_client, post_signed};
use crate::lastfm::config::LastfmConfig;
use crate::lastfm::credentials::Credentials;
use crate::scrobble::ScrobbleError;

/// What the user ends up with after authorising: the session key to store as a secret, and
/// the account name to show.
#[derive(Clone, PartialEq, Eq)]
pub struct LastfmSession {
    pub key: String,
    pub username: String,
}

/// Written by hand: a session key is a secret.
impl std::fmt::Debug for LastfmSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LastfmSession")
            .field("key", &"<redacted>")
            .field("username", &self.username)
            .finish()
    }
}

/// The page the user has to open to grant access. The UI opens it; this crate never does.
pub fn authorize_url(api_key: &str, token: &str) -> String {
    format!("https://www.last.fm/api/auth/?api_key={api_key}&token={token}")
}

/// The desktop authentication flow: `auth.getToken`, the user visits `authorize_url`, then
/// `auth.getSession` exchanges the token for a session key that does not expire.
pub struct LastfmAuth {
    http: Client,
    api_url: String,
    credentials: Credentials,
}

impl LastfmAuth {
    pub fn new(config: &LastfmConfig, credentials: Credentials) -> Result<Self, ScrobbleError> {
        Ok(Self {
            http: http_client(config.timeout_secs)?,
            api_url: config.api_url.clone(),
            credentials: credentials.clone(),
        })
    }

    /// Step one: a request token.
    pub fn request_token(&self) -> Result<String, ScrobbleError> {
        let body = post_signed(
            &self.http,
            &self.api_url,
            &self.credentials,
            None,
            vec![("method".to_string(), "auth.getToken".to_string())],
        )?;
        body.get("token")
            .and_then(serde_json::Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| ScrobbleError::Rejected("no token in the reply".to_string()))
    }

    /// Step two: the URL to open. The user authorises there, then step three runs.
    pub fn authorize_url(&self, token: &str) -> String {
        authorize_url(self.credentials.api_key(), token)
    }

    /// Step three: exchange the authorised token for a session key.
    ///
    /// Called before the user has authorised, Last.fm answers error 14 ("unauthorized
    /// token"), which maps to a rejection — the UI should ask the user to finish in the
    /// browser and try again.
    pub fn fetch_session(&self, token: &str) -> Result<LastfmSession, ScrobbleError> {
        let body = post_signed(
            &self.http,
            &self.api_url,
            &self.credentials,
            None,
            vec![
                ("method".to_string(), "auth.getSession".to_string()),
                ("token".to_string(), token.to_string()),
            ],
        )?;
        let session = body
            .get("session")
            .ok_or_else(|| ScrobbleError::Rejected("no session in the reply".to_string()))?;
        let key = session
            .get("key")
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| ScrobbleError::Rejected("no session key in the reply".to_string()))?;
        Ok(LastfmSession {
            key: key.to_string(),
            username: session
                .get("name")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .to_string(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http_testing::{Canned, FakeServer};

    fn credentials() -> Credentials {
        Credentials::new("KEY", "secret")
    }

    fn auth(server: &FakeServer) -> LastfmAuth {
        let config = LastfmConfig {
            enabled: true,
            api_url: server.base_url().to_string(),
            timeout_secs: 5,
        };
        LastfmAuth::new(&config, credentials()).unwrap()
    }

    /// The form body as name/value pairs, so a test can assert on one parameter.
    fn form(body: &str) -> Vec<(String, String)> {
        body.split('&')
            .filter_map(|pair| pair.split_once('='))
            .map(|(name, value)| (name.to_string(), value.to_string()))
            .collect()
    }

    fn value(body: &str, name: &str) -> Option<String> {
        form(body)
            .into_iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value)
    }

    #[test]
    fn the_authorize_url_carries_the_api_key_and_token() {
        assert_eq!(
            authorize_url("KEY", "TOKEN"),
            "https://www.last.fm/api/auth/?api_key=KEY&token=TOKEN"
        );
    }

    #[test]
    fn request_token_posts_a_signed_call_and_returns_the_token() {
        let server = FakeServer::start(vec![Canned::ok(r#"{"token": "a-request-token"}"#)]);
        let auth = auth(&server);
        assert_eq!(auth.request_token().unwrap(), "a-request-token");

        let request = &server.requests()[0];
        assert_eq!(request.method(), "POST");
        assert_eq!(
            value(&request.body, "method").as_deref(),
            Some("auth.getToken")
        );
        assert_eq!(value(&request.body, "api_key").as_deref(), Some("KEY"));
        assert_eq!(value(&request.body, "format").as_deref(), Some("json"));
        // Signed, and the secret itself is never sent.
        assert_eq!(
            value(&request.body, "api_sig").map(|sig| sig.len()),
            Some(32)
        );
        assert!(!request.body.contains("secret"), "{}", request.body);
    }

    #[test]
    fn the_signature_matches_what_the_documented_rule_produces() {
        let server = FakeServer::start(vec![Canned::ok(r#"{"token": "t"}"#)]);
        let auth = auth(&server);
        auth.request_token().unwrap();

        let body = &server.requests()[0].body;
        let signed = crate::lastfm::sign::signature(
            &[
                ("method".to_string(), "auth.getToken".to_string()),
                ("api_key".to_string(), "KEY".to_string()),
            ],
            "secret",
        );
        assert_eq!(value(body, "api_sig").as_deref(), Some(signed.as_str()));
    }

    #[test]
    fn fetch_session_returns_the_key_and_the_account_name() {
        let server = FakeServer::start(vec![Canned::ok(
            r#"{"session": {"name": "dunlin-user", "key": "a-session-key", "subscriber": 0}}"#,
        )]);
        let auth = auth(&server);
        let session = auth.fetch_session("a-request-token").unwrap();
        assert_eq!(session.key, "a-session-key");
        assert_eq!(session.username, "dunlin-user");

        let body = &server.requests()[0].body;
        assert_eq!(value(body, "method").as_deref(), Some("auth.getSession"));
        assert_eq!(value(body, "token").as_deref(), Some("a-request-token"));
    }

    #[test]
    fn an_unauthorised_token_is_reported_not_stored() {
        let server = FakeServer::start(vec![Canned::json(
            403,
            "Forbidden",
            r#"{"error": 14, "message": "This token has not been authorized"}"#,
        )]);
        let auth = auth(&server);
        let err = auth.fetch_session("not-yet").unwrap_err();
        assert!(err.is_permanent(), "{err}");
        assert!(err.to_string().contains("14"), "{err}");
    }

    #[test]
    fn an_invalid_api_key_reads_as_not_configured() {
        let server = FakeServer::start(vec![Canned::json(
            403,
            "Forbidden",
            r#"{"error": 10, "message": "Invalid API key"}"#,
        )]);
        let auth = auth(&server);
        assert_eq!(
            auth.request_token().unwrap_err(),
            ScrobbleError::NotConfigured("Last.fm")
        );
    }

    #[test]
    fn a_reply_without_a_session_is_a_rejection() {
        let server = FakeServer::start(vec![Canned::ok(r#"{"unexpected": true}"#)]);
        let auth = auth(&server);
        assert!(auth.fetch_session("t").unwrap_err().is_permanent());
    }

    #[test]
    fn the_service_being_offline_is_transient() {
        let server = FakeServer::start(vec![Canned::json(
            500,
            "Server Error",
            r#"{"error": 11, "message": "Service Offline"}"#,
        )]);
        let auth = auth(&server);
        let err = auth.request_token().unwrap_err();
        assert!(matches!(err, ScrobbleError::Transient(_)), "{err}");
    }

    #[test]
    fn a_session_debug_never_shows_the_key() {
        let session = LastfmSession {
            key: "very-secret-key".to_string(),
            username: "dunlin-user".to_string(),
        };
        let text = format!("{session:?}");
        assert!(!text.contains("very-secret-key"), "{text}");
        assert!(text.contains("dunlin-user"), "{text}");
    }
}
