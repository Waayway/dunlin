//! ListenBrainz: `POST /1/submit-listens` with a user token.
//!
//! `payload` builds the request bodies (pure, unit-tested), `client` talks HTTP and maps
//! status codes to `ScrobbleError`. The tracker, the offline queue and the worker thread
//! all come from `crate::scrobble`.

mod client;
mod payload;

pub use client::ListenBrainzClient;
pub use integration_config::ListenBrainzConfig;
pub use payload::{SubmitListens, now_playing_body, single_listens_body};
