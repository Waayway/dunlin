use crate::error::HttpError;
use crate::root_store::{RootStore, bundled_config};
use rustls::pki_types::CertificateDer;

/// An HTTPS client builder trusting the roots this platform ships with
/// ([`RootStore::platform_default`]).
///
/// The call every shared crate makes. Everything else about the client — timeouts, size
/// limits, headers — stays the caller's business; this only answers the roots question.
pub fn client_builder() -> Result<reqwest::ClientBuilder, HttpError> {
    client_builder_with(RootStore::default(), &[])
}

/// [`client_builder`] with the policy spelled out, plus certificates to trust on top of
/// it.
///
/// `extra_roots` exists for two callers: a test that has to prove the roots are really
/// consulted (`tests/roots.rs`), and a future "trust this certificate" setting. With
/// [`RootStore::Platform`] on Android it will come back as [`HttpError::Client`] — see
/// that variant.
pub fn client_builder_with(
    roots: RootStore,
    extra_roots: &[CertificateDer<'static>],
) -> Result<reqwest::ClientBuilder, HttpError> {
    let builder = reqwest::Client::builder();
    Ok(match roots {
        RootStore::Platform => builder.tls_certs_merge(certificates(extra_roots)?),
        RootStore::Bundled => builder.tls_backend_preconfigured(bundled_config(extra_roots)?),
    })
}

/// [`client_builder`] for a caller that is already on a thread of its own and wants
/// blocking calls — `audio-engine`'s HTTP and DASH sources, which run on the engine's
/// prefetch threads and have no reactor to await on.
#[cfg(feature = "blocking")]
pub fn blocking_client_builder() -> Result<reqwest::blocking::ClientBuilder, HttpError> {
    blocking_client_builder_with(RootStore::default(), &[])
}

/// [`blocking_client_builder`] with the policy spelled out. Same contract as
/// [`client_builder_with`].
#[cfg(feature = "blocking")]
pub fn blocking_client_builder_with(
    roots: RootStore,
    extra_roots: &[CertificateDer<'static>],
) -> Result<reqwest::blocking::ClientBuilder, HttpError> {
    let builder = reqwest::blocking::Client::builder();
    Ok(match roots {
        RootStore::Platform => builder.tls_certs_merge(certificates(extra_roots)?),
        RootStore::Bundled => builder.tls_backend_preconfigured(bundled_config(extra_roots)?),
    })
}

/// DER bytes as the certificate type reqwest's own root list takes. Only the
/// [`RootStore::Platform`] path needs the conversion; the bundled path hands the same
/// bytes to `rustls` directly.
fn certificates(
    extra_roots: &[CertificateDer<'static>],
) -> Result<Vec<reqwest::Certificate>, HttpError> {
    extra_roots
        .iter()
        .map(|root| {
            reqwest::Certificate::from_der(root).map_err(|error| HttpError::Root(error.to_string()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Both policies produce a client, on this host, with no roots added. The handshake
    /// behaviour is `tests/roots.rs`; this is the cheap "did the configuration even
    /// assemble" half, and it is what would catch a `rustls` major that makes
    /// `tls_backend_preconfigured`'s `Any` downcast miss.
    #[test]
    fn both_policies_build_a_client() {
        for roots in [RootStore::Platform, RootStore::Bundled] {
            let client = client_builder_with(roots, &[]).and_then(|builder| {
                builder
                    .build()
                    .map_err(|e| HttpError::Client(e.to_string()))
            });
            assert!(client.is_ok(), "{roots:?} did not build: {client:?}");
        }
    }

    #[test]
    fn the_default_policy_is_the_platforms() {
        assert_eq!(RootStore::default(), RootStore::platform_default());
        // The decision this phase made, stated as an assertion rather than only in a
        // comment: Android is the one target that does not use the platform store.
        #[cfg(target_os = "android")]
        assert_eq!(RootStore::platform_default(), RootStore::Bundled);
        #[cfg(not(target_os = "android"))]
        assert_eq!(RootStore::platform_default(), RootStore::Platform);
    }

    #[test]
    fn the_bundled_store_is_not_empty() {
        assert!(crate::root_store::bundled_root_count() > 50);
    }

    #[test]
    fn rubbish_is_not_accepted_as_a_root() {
        let not_a_certificate = vec![CertificateDer::from(vec![0x30, 0x00])];
        assert!(matches!(
            client_builder_with(RootStore::Bundled, &not_a_certificate),
            Err(HttpError::Root(_))
        ));
    }
}
