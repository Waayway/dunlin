//! The UniFFI surface over [`dunlin_core`]: one object, one listener, one secret-store
//! callback, one error enum, and the records and enums the facade already speaks.
//!
//! There is deliberately almost nothing here. Every record and enum in
//! [`dunlin_core::dto`] is exported with `#[uniffi::remote(...)]`, which restates its
//! shape for the generator without a second copy of the type and without a conversion
//! layer that could drift. The only *new* types are the ones an FFI needs and plain Rust
//! does not: [`DunlinError`] (a closed error enum), [`PlayerListener`] and
//! [`SecretStoreCallback`] (foreign-implemented traits) and [`SubscriptionHandle`].
//!
//! The async story: every exported method is `async` and runs on a `tokio` runtime
//! **owned by the [`DunlinCore`] object** — see `runtime.rs`. The foreign side awaits a
//! join handle, so a Kotlin `suspend fun` or a Swift `await` never blocks a UI thread and
//! Rust always has the reactor its HTTP stack needs.
//!
//! Nothing crosses this boundary as a panic: every fallible method returns
//! `Result<_, DunlinError>`, which Kotlin turns into `BackendResult.Failed(message)`.

mod callbacks;
mod core_object;
mod enums;
mod error;
mod foreign_sink;
mod real_config;
mod real_core;
mod records;
mod runtime;
mod secrets;
mod sink_callback;
mod sink_self_test;
mod sink_stats;

pub use callbacks::{PlayerListener, SubscriptionHandle};
pub use core_object::DunlinCore;
pub use error::DunlinError;
pub use real_config::{CoreConfig, CoreInfo};
pub use secrets::SecretStoreCallback;
pub use sink_callback::{PcmSinkCallback, SinkError};
pub use sink_self_test::check_pcm_sink;
pub use sink_stats::SinkStats;

uniffi::setup_scaffolding!();
