use std::sync::Arc;

use rustls::ClientConfig;
use rustls::crypto::CryptoProvider;
use rustls::pki_types::CertificateDer;

use crate::error::HttpError;

/// Which certificate authorities an HTTPS client trusts.
///
/// A value, not a `cfg`: [`RootStore::platform_default`] is the only thing that looks at
/// the target, so both policies compile everywhere and the Android one can be
/// handshake-tested on a build host that cannot run Android at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RootStore {
    /// The operating system's own store, through the `rustls-platform-verifier` reqwest
    /// already uses by default: the macOS/iOS Security framework, the Windows CryptoAPI
    /// store, `/etc/ssl` on an ordinary Linux. Honours a CA the user or the administrator
    /// installed, and updates with the OS.
    ///
    /// Not usable on Android without JNI initialisation and a Kotlin component — see the
    /// crate docs.
    Platform,
    /// The Mozilla root programme's CA set from `webpki-roots`, compiled into the binary.
    /// What Android uses here: no JNI, no AAR, no initialisation step, and no
    /// user-installed CA either.
    Bundled,
}

impl RootStore {
    /// The policy this target ships with.
    ///
    /// The one place in the repository where the Android answer differs, and the only
    /// `cfg` in this crate. Desktop behaviour is byte-for-byte what it was before this
    /// crate existed: reqwest's own default.
    pub const fn platform_default() -> Self {
        #[cfg(target_os = "android")]
        {
            Self::Bundled
        }
        #[cfg(not(target_os = "android"))]
        {
            Self::Platform
        }
    }
}

impl Default for RootStore {
    fn default() -> Self {
        Self::platform_default()
    }
}

/// The ALPN list reqwest puts on a client config it builds itself
/// (`HttpVersionPref::All`). A preconfigured config gets handed straight to the connector
/// with no ALPN of reqwest's own, so advertising the same two protocols here is what keeps
/// a `Bundled` client HTTP/2-capable instead of quietly HTTP/1.1-only.
const ALPN: [&[u8]; 2] = [b"h2", b"http/1.1"];

/// A `rustls` client configuration over the bundled roots, plus `extra_roots`.
///
/// Built with whatever crypto provider the process already installed, falling back to
/// `aws-lc-rs` — the same order and the same provider reqwest itself picks, so switching
/// to this configuration changes the trusted roots and nothing else about the handshake.
pub(crate) fn bundled_config(
    extra_roots: &[CertificateDer<'static>],
) -> Result<ClientConfig, HttpError> {
    let mut roots = rustls::RootCertStore {
        roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
    };
    for root in extra_roots {
        roots
            .add(root.clone())
            .map_err(|error| HttpError::Root(error.to_string()))?;
    }
    let mut config = ClientConfig::builder_with_provider(provider())
        .with_safe_default_protocol_versions()
        .map_err(|error| HttpError::Client(error.to_string()))?
        .with_root_certificates(roots)
        .with_no_client_auth();
    config.alpn_protocols = ALPN.iter().map(|protocol| protocol.to_vec()).collect();
    Ok(config)
}

/// How many authorities a [`RootStore::Bundled`] client trusts before any extra root is
/// added.
///
/// Worth having in public: a silently empty root store would make every HTTPS call fail
/// in a way that reads exactly like a network fault, and this is the number a diagnostics
/// screen can show to tell the two apart without naming a single certificate.
pub fn bundled_root_count() -> usize {
    webpki_roots::TLS_SERVER_ROOTS.len()
}

fn provider() -> Arc<CryptoProvider> {
    CryptoProvider::get_default()
        .cloned()
        .unwrap_or_else(|| Arc::new(rustls::crypto::aws_lc_rs::default_provider()))
}
