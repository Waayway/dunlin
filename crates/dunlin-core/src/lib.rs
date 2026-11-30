//! The headless application facade: everything an app does, with no UI and no platform
//! code in sight.
//!
//! [`Core`] owns the services behind `app_core`'s traits (`Session`, `Catalog`,
//! `Library`, `Player`, `LyricsProvider`, `PlayHistory`, `PlayReporter`) plus the
//! persisted `Settings`, and exposes the app's operations as plain async methods over
//! plain Rust values. It is deliberately the *same* set of operations the Android
//! `Backend` interface declares, because `crates/dunlin-ffi` is nothing but a UniFFI
//! wrapper around this crate and a Kotlin `RustBackend : Backend` is nothing but a
//! wrapper around that.
//!
//! Three rules shape the surface:
//!
//! - **Ids in, records out.** Every method takes `String` ids and returns the records in
//!   [`dto`], so the whole facade crosses an FFI boundary without a conversion layer in
//!   the middle. The service traits keep speaking `app_core`'s own types.
//! - **Nothing panics and nothing leaks a service error.** Every fallible method returns
//!   [`FacadeError`], which is a closed set a UI can render.
//! - **The backend owns the filters.** The block list and the AI rule (decision D4) are
//!   applied *here*, not by a caller: a playable list never contains an AI-tagged track
//!   while they are off, `search` always does (so an exact-title search still finds it),
//!   and [`Core::play`] of one is refused with [`FacadeError::AiTrackBlocked`].
//!
//! No `uniffi`, no `gpui`, no platform crate: this is the crate the desktop shell could
//! be rebuilt on top of, and it is what makes the app testable with no UI at all
//! (`tests/`, driven entirely by [`Core::fake`]).

mod config;
mod core;
pub mod dto;
mod error;
mod fake;
mod listener;
mod no_devices;
mod ops;
mod pump;
mod real;
mod track_cache;

pub use config::CoreConfig;
pub use core::Core;
pub use error::FacadeError;
pub use listener::{PlayerListener, Subscription};
pub use no_devices::NoDevices;
pub use pump::PumpOutcome;
pub use real::{CatalogServices, RealDefaults, RealDirs, RealParts, RealReport, SinkFactory};
