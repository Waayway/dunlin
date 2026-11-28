//! The scrobbling core, shared by every scrobbling service.
//!
//! `tracker` decides *when* a listen happened (a pure state machine over `PlayerState`
//! snapshots), `queue` keeps listens on disk until a service accepted them, and `service`
//! joins the two on a worker thread. A service only has to implement `Scrobbler`:
//! ListenBrainz and Last.fm both do, and both reuse everything here.

mod config;
mod error;
mod listen;
mod queue;
mod scrobbler;
mod service;
mod tracker;

pub use config::ScrobbleConfig;
pub use error::ScrobbleError;
pub use listen::{Listen, ListenInfo, unix_secs};
pub use queue::{ListenQueue, QueueError, QueuedListen};
pub use scrobbler::Scrobbler;
pub use service::{FlushOutcome, ScrobbleHandle, ScrobbleService, start};
pub use tracker::{ListenTracker, TrackerEvent, TrackerRules};

#[cfg(test)]
mod testing;
