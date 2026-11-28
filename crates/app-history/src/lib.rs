//! The local, private play history: a SQLite table of every track that counted as a
//! listen on this machine.
//!
//! Its own crate rather than part of `app-store` because the concerns do not meet:
//! `app-store` is the session blob and the OS keyring (secrets, one value, no queries),
//! this is a growing table with a query API and a SQLite dependency nothing else needs.
//!
//! `recorder` is the only writer and the only thing that touches the player; `store`
//! answers the `app_core::PlayHistory` trait the UI loads through.

mod context_column;
mod error;
mod noop;
mod qualities;
mod queries;
mod recorder;
mod schema;
mod store;

pub use error::HistoryError;
pub use noop::NoopPlayHistory;
pub use recorder::{RecorderHandle, start, to_play};
pub use store::SqliteHistory;

#[cfg(test)]
mod tests;
