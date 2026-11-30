//! One place where this app's HTTPS clients are built, so there is one answer to "which
//! certificate authorities does Dunlin trust?" per platform instead of one per call site.
//!
//! Every shared crate that speaks HTTPS — `app-images` for cover art, `audio-engine` for
//! the stream sources — goes through [`client_builder`] (or [`blocking_client_builder`])
//! rather than through `reqwest::Client::builder()` directly. What that buys is the
//! [`RootStore`] decision below, which is **not** the same on a desktop as on Android.
//!
//! ## Why this crate exists at all
//!
//! `reqwest` 0.13's `rustls` feature pulls in `rustls-platform-verifier` and uses it for
//! every client that adds no root certificate of its own
//! (`reqwest-0.13.5/src/async_impl/client.rs`, the `TlsBackend::Rustls` arm:
//! `rustls_platform_verifier::Verifier::new(provider)`). On a desktop that is the right
//! answer and nothing here changes it. On Android that crate needs a JVM: it calls
//! Android's own `X509TrustManager` through JNI, which has to be initialised first with a
//! `JNIEnv` and an app `Context` (`rustls-platform-verifier-0.7.1/src/android.rs`,
//! `init_with_env`/`init_with_refs`), and its `global()` is an
//! `.expect("Expect rustls-platform-verifier to be initialized")` — so an uninitialised
//! process does not fall back, it panics inside the TLS verifier. Initialising it also
//! means shipping that crate's Kotlin component in the app.
//!
//! So on Android this crate trusts [`RootStore::Bundled`]: the Mozilla root programme's
//! CA set from `webpki-roots`, compiled into `libdunlin_ffi.so`. No JNI, no extra AAR, no
//! `init` the app can forget to call. The trade-offs are real and are the reason this
//! module is as wordy as it is:
//!
//! - **a CA the user installed is not trusted.** A corporate MITM proxy, mitmproxy for
//!   debugging, a captive portal that re-signs TLS: all of them fail. Android's own
//!   `network_security_config` cannot change it either, because this list is not Android's.
//! - **the list only moves when the app does.** A newly distrusted root stays trusted, and
//!   a newly added one stays unknown, until a release ships a newer `webpki-roots`.
//! - **if TIDAL ever changes CA to one outside the Mozilla set** (or pins), playback
//!   breaks on every installed copy until an update. That is the failure mode to watch.
//!
//! A future phase can take the other road without touching a call site: add
//! `rustls-platform-verifier`'s Kotlin component to the Android app, call
//! `rustls_platform_verifier::android::init_with_env` from a JNI entry point as the
//! library loads, and make [`RootStore::platform_default`] answer [`RootStore::Platform`]
//! on Android too. Everything else here already works that way — which is also why the
//! two policies are a runtime value and not a `cfg` around the builder: the Android policy
//! is compiled, exercised and handshake-tested on this build host (`tests/roots.rs`),
//! where no Android target can run.
//!
//! ## What this crate does *not* reach
//!
//! `tidal-api` talks to TIDAL through `tidlers`, which builds its own client with
//! `reqwest::Client::new()` (`tidlers-0.6.0/src/requests.rs:116`) and exposes no way to
//! pass one in. Those calls therefore still take reqwest's default — the platform verifier
//! — whatever this crate decides. See the phase 9g report: it needs either a small
//! upstream addition to `tidlers` (a `TidalClient` that accepts a `reqwest::Client`) or the
//! platform-verifier initialisation above. Cover art and audio streaming do go through
//! here.

mod builder;
mod error;
mod root_store;

#[cfg(feature = "blocking")]
pub use builder::{blocking_client_builder, blocking_client_builder_with};
pub use builder::{client_builder, client_builder_with};
pub use error::HttpError;
pub use root_store::{RootStore, bundled_root_count};

/// A DER-encoded certificate, as both [`client_builder_with`] and `rustls` want it.
/// Re-exported so a caller (or a test) does not have to depend on `rustls` to name one.
pub type RootCertificate = rustls::pki_types::CertificateDer<'static>;
