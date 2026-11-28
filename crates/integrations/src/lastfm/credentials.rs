use crate::scrobble::ScrobbleError;

const API_KEY_VAR: &str = "DUNLIN_LASTFM_API_KEY";
const API_SECRET_VAR: &str = "DUNLIN_LASTFM_API_SECRET";

/// The application's own Last.fm API key and secret — not the user's credentials.
///
/// They are never compiled in: the owner has no key yet, and a secret in the source would
/// be published with it. They come from the environment (or from config, which the app may
/// fill from the environment), and until they are set everything Last.fm reports
/// `NotConfigured`.
#[derive(Clone, PartialEq, Eq)]
pub struct Credentials {
    api_key: String,
    api_secret: String,
}

/// Written by hand: the secret must never reach a log or a panic message.
impl std::fmt::Debug for Credentials {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Credentials")
            .field("api_key", &self.api_key)
            .field("api_secret", &"<redacted>")
            .finish()
    }
}

impl Credentials {
    pub fn new(api_key: impl Into<String>, api_secret: impl Into<String>) -> Self {
        Self {
            api_key: api_key.into(),
            api_secret: api_secret.into(),
        }
    }

    /// From `DUNLIN_LASTFM_API_KEY` and `DUNLIN_LASTFM_API_SECRET`. Either one missing or
    /// blank is `NotConfigured`, which is the normal state until the owner registers an
    /// application with Last.fm.
    pub fn from_env() -> Result<Self, ScrobbleError> {
        let key = std::env::var(API_KEY_VAR).unwrap_or_default();
        let secret = std::env::var(API_SECRET_VAR).unwrap_or_default();
        Self::from_parts(&key, &secret)
    }

    /// The same check for values that came from somewhere else (a config file the app
    /// read, say).
    pub fn from_parts(api_key: &str, api_secret: &str) -> Result<Self, ScrobbleError> {
        if api_key.trim().is_empty() || api_secret.trim().is_empty() {
            return Err(ScrobbleError::NotConfigured("Last.fm"));
        }
        Ok(Self::new(api_key.trim(), api_secret.trim()))
    }

    pub fn api_key(&self) -> &str {
        &self.api_key
    }

    pub fn api_secret(&self) -> &str {
        &self.api_secret
    }

    /// The names of the two environment variables, for error messages and documentation.
    pub fn env_var_names() -> [&'static str; 2] {
        [API_KEY_VAR, API_SECRET_VAR]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blank_key_or_secret_is_not_configured() {
        assert_eq!(
            Credentials::from_parts("", "secret").unwrap_err(),
            ScrobbleError::NotConfigured("Last.fm")
        );
        assert_eq!(
            Credentials::from_parts("key", "   ").unwrap_err(),
            ScrobbleError::NotConfigured("Last.fm")
        );
    }

    #[test]
    fn surrounding_whitespace_is_trimmed() {
        let credentials = Credentials::from_parts("  key  ", "\tsecret\n").unwrap();
        assert_eq!(credentials.api_key(), "key");
        assert_eq!(credentials.api_secret(), "secret");
    }

    #[test]
    fn debug_output_never_contains_the_secret() {
        let credentials = Credentials::new("key", "super-secret");
        let text = format!("{credentials:?}");
        assert!(!text.contains("super-secret"), "{text}");
        assert!(text.contains("key"), "{text}");
    }

    #[test]
    fn the_env_var_names_are_the_documented_ones() {
        assert_eq!(
            Credentials::env_var_names(),
            ["DUNLIN_LASTFM_API_KEY", "DUNLIN_LASTFM_API_SECRET"]
        );
    }
}
