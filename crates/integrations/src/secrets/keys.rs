//! The key names the integrations use in a `SecretStore`. They are stable: the app's
//! keyring entries are named after them.

/// A ListenBrainz user token (from <https://listenbrainz.org/settings/>).
pub const LISTENBRAINZ_TOKEN: &str = "listenbrainz.user-token";

/// A Last.fm session key, obtained once through the desktop auth flow.
pub const LASTFM_SESSION_KEY: &str = "lastfm.session-key";

/// The Last.fm account name that the session key belongs to (not a secret, but it is
/// stored next to the key so that both are cleared together).
pub const LASTFM_USERNAME: &str = "lastfm.username";
