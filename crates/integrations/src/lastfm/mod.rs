//! Last.fm: the desktop authentication flow, signed calls, now-playing and scrobbles.
//!
//! `sign` and `params` are pure and unit-tested; `auth` and `client` add HTTP. The
//! tracker, the offline queue and the worker thread come from `crate::scrobble`, so a
//! listen that Last.fm refused is retried by exactly the same code as a ListenBrainz one.
//!
//! The owner has no API key yet: `Credentials::from_env` reads `DUNLIN_LASTFM_API_KEY` and
//! `DUNLIN_LASTFM_API_SECRET`, and everything reports `NotConfigured` until they are set.

mod auth;
mod call;
mod client;
mod credentials;
mod error_code;
mod params;
mod sign;

pub use auth::{LastfmAuth, LastfmSession, authorize_url};
pub use client::LastfmClient;
pub use credentials::Credentials;
pub use error_code::classify_error_code;
pub use integration_config::LastfmConfig;
pub use params::{now_playing_params, scrobble_params};
pub use sign::signature;
