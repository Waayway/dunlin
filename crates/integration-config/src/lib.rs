//! The integrations' configuration, as plain serde types and nothing else.
//!
//! It is its own crate because three crates need to agree on it and only one of them
//! wants the machinery behind it: `integrations` *runs* MPRIS, scrobbling and Discord
//! presence (and so pulls in reqwest, mpris-server and discord-rich-presence),
//! `app-settings` has to persist the config inside `Settings`, and `app-ui` has to draw a
//! toggle for each `enabled` flag. Putting these structs here keeps the heavy crate out
//! of the settings' and the UI's dependency trees while still giving everyone *one*
//! definition of the config — the alternative (a second, UI-shaped copy of the flags that
//! something maps across) is how two sources of truth start.
//!
//! No secret is ever in here: a ListenBrainz token and a Last.fm session key live in the
//! OS keyring behind `integrations::SecretStore`, and the Last.fm API key and the Discord
//! application id come from the environment.

mod integrations_config;
mod lastfm_config;
mod listenbrainz_config;
mod mpris_config;
mod presence_config;
mod scrobble_config;

pub use integrations_config::IntegrationsConfig;
pub use lastfm_config::LastfmConfig;
pub use listenbrainz_config::ListenBrainzConfig;
pub use mpris_config::MprisConfig;
pub use presence_config::{PresenceConfig, TimestampMode};
pub use scrobble_config::ScrobbleConfig;
