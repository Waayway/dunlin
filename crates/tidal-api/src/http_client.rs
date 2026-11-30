//! Which HTTPS client the TIDAL API calls go through, decided once per process.
//!
//! `tidlers` builds `reqwest::Client::new()` unless somebody hands it a client
//! (`tidlers::set_http_client`, see `vendor/tidlers/VENDOR.md`). A client with no root
//! certificate of its own means reqwest's rustls backend reaches for
//! `rustls-platform-verifier`, which on Android panics in a process that never
//! initialised it through JNI. So on Android, and only there, this installs an
//! [`app_http`] client instead.

use app_http::{RootStore, client_builder_with};

use crate::error::TidalApiError;

/// What [`install_http_client`] found and did, so a caller can log it and a test can
/// assert on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HttpClientInstall {
    /// This target leaves `tidlers` on reqwest's own default client. The desktop answer.
    NotNeeded,
    /// An `app_http` client over the named root store is now the one every TIDAL API call
    /// in this process uses.
    Installed(RootStore),
    /// A client was already installed — ours was dropped and the installed one kept.
    /// Normal, not a fault: the call is idempotent on purpose because more than one place
    /// may reasonably make it (the FFI at start-up, `TidalSession::new`).
    AlreadyInstalled,
}

/// Whether this target needs a client of ours, and which roots it should trust.
///
/// **The decision, as a pure function of the target name rather than a `cfg`**, so both
/// answers are compiled and tested on a build host that cannot run Android — the same
/// reason `app_http::RootStore` is a value and not a `cfg`.
///
/// Android gets [`RootStore::Bundled`]. Everything else gets `None`, which means
/// `tidlers` keeps building its own client:
///
/// - **Why not inject everywhere.** Injecting one builder on every target would make the
///   desktop and the phone behave identically, which is worth something. But
///   `app_http::client_builder()` on a desktop resolves to [`RootStore::Platform`], and
///   handing reqwest a client that *adds no root* is not the same object as reqwest's own
///   default even when the policy matches — it is our code in the TLS path of every TIDAL
///   call on Linux, macOS and Windows, for a problem none of them has. The desktop's TLS
///   roots are not this phase's to change.
/// - **Why this is not a smaller change than it looks.** The Android arm is the whole
///   point: without it, login, catalogue, library, lyrics and every stream manifest panic
///   inside the TLS verifier on a phone. With it, the TIDAL API joins cover art and audio
///   streaming on the one client builder the app has.
/// - **What Android gives up** is `app_http`'s to document, and it does
///   (`crates/app-http/src/lib.rs`): a user-installed CA is not trusted and the root list
///   only moves when the app does.
pub(crate) fn roots_for(target_os: &str) -> Option<RootStore> {
    match target_os {
        "android" => Some(RootStore::Bundled),
        _ => None,
    }
}

/// Installs the TIDAL API's HTTPS client for *this* target, if it needs one.
///
/// Must run before the first request, and does: [`TidalSession::new`](crate::TidalSession)
/// calls it before it constructs a `tidlers` client, and that session is also where every
/// other service's client handle comes from. A host that wants to decide earlier (and log
/// the outcome) may call it itself — a second call is [`HttpClientInstall::AlreadyInstalled`]
/// and never a panic.
pub fn install_http_client() -> Result<HttpClientInstall, TidalApiError> {
    // `std::env::consts::OS` is the compiled-in target name, so this is the same constant
    // a `cfg(target_os = ...)` would branch on — only reachable by a test.
    install_http_client_for(std::env::consts::OS)
}

fn install_http_client_for(target_os: &str) -> Result<HttpClientInstall, TidalApiError> {
    let Some(roots) = roots_for(target_os) else {
        return Ok(HttpClientInstall::NotNeeded);
    };
    let client = client_builder_with(roots, &[])?
        .build()
        .map_err(|error| app_http::HttpError::Client(error.to_string()))?;
    Ok(match tidlers::set_http_client(client) {
        Ok(()) => HttpClientInstall::Installed(roots),
        Err(_rejected) => HttpClientInstall::AlreadyInstalled,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn android_trusts_the_bundled_roots() {
        assert_eq!(roots_for("android"), Some(RootStore::Bundled));
    }

    #[test]
    fn every_desktop_is_left_on_reqwests_own_client() {
        for target_os in ["linux", "macos", "windows", "freebsd", "ios"] {
            assert_eq!(
                roots_for(target_os),
                None,
                "{target_os} must keep reqwest's default client"
            );
        }
    }

    /// The branch this host takes, end to end. Not `Installed`, because this is not
    /// Android — and that is the assertion: a desktop build installs nothing, so the
    /// desktop's TLS behaviour is byte-for-byte what it was before this phase.
    #[test]
    fn this_build_host_installs_nothing() {
        assert_eq!(
            install_http_client().expect("deciding not to install cannot fail"),
            HttpClientInstall::NotNeeded
        );
    }

    /// The Android branch, executed here: it really builds a client and really installs
    /// it, which is the half `roots_for` cannot prove. Idempotent, so it says nothing
    /// about which of the two outcomes it gets — only that both are outcomes and neither
    /// is a panic.
    #[test]
    fn the_android_branch_builds_and_installs_a_client_on_this_host_too() {
        let first = install_http_client_for("android").expect("the bundled roots build here");
        assert!(matches!(
            first,
            HttpClientInstall::Installed(RootStore::Bundled) | HttpClientInstall::AlreadyInstalled
        ));
        assert_eq!(
            install_http_client_for("android").expect("a second call is not a failure"),
            HttpClientInstall::AlreadyInstalled,
            "the second call must not swap the client under a request in flight"
        );
    }
}
