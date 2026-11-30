//! The roots are really consulted.
//!
//! Building a client proves nothing on its own: a root store that is empty, ignored or
//! replaced by "trust everything" all build just as happily. So each policy is pointed at
//! a local TLS server whose certificate no authority has signed, twice — once plain
//! (expect a rejected handshake) and once with that certificate as an extra root (expect
//! `200 ok`). The pair is what rules out both "nothing is verified" and "nothing is
//! trusted".
//!
//! [`RootStore::Bundled`] is the Android policy. It runs *here*, on the build host, which
//! is the whole reason the policy is a value rather than a `cfg`: this file is the only
//! place in the repository where Android's TLS decision is actually executed.

mod support;

use app_http::{RootCertificate, RootStore, client_builder_with};
use support::TlsServer;

async fn get(
    roots: RootStore,
    extra: &[RootCertificate],
    url: &str,
) -> Result<(u16, String), String> {
    let client = client_builder_with(roots, extra)
        .map_err(|error| error.to_string())?
        .build()
        .map_err(|error| error.to_string())?;
    let response = client.get(url).send().await.map_err(|e| e.to_string())?;
    let status = response.status().as_u16();
    let body = response.text().await.map_err(|e| e.to_string())?;
    Ok((status, body))
}

#[tokio::test]
async fn bundled_roots_reject_a_self_signed_server() {
    let server = TlsServer::start();
    let failure = get(RootStore::Bundled, &[], &server.url())
        .await
        .expect_err("a certificate no CA signed must not be accepted");
    // The message is reqwest's, not ours; asserting on its *shape* is the most that can
    // be said without pinning a dependency's wording. What matters is that it failed.
    assert!(
        !failure.is_empty(),
        "the handshake failed without saying why"
    );
}

#[tokio::test]
async fn bundled_roots_accept_the_server_when_its_certificate_is_an_extra_root() {
    let server = TlsServer::start();
    let (status, body) = get(RootStore::Bundled, &[server.certificate()], &server.url())
        .await
        .expect("the server's own certificate as a root must be enough");
    assert_eq!(status, 200);
    assert_eq!(body, support::BODY);
}

/// The desktop policy, unchanged by this phase, held to the same standard. Not run on
/// Android, where `RootStore::Platform` needs JNI initialisation this process has not done
/// and reqwest cannot add an extra root to the platform verifier at all.
#[cfg(not(target_os = "android"))]
#[tokio::test]
async fn platform_roots_reject_a_self_signed_server_and_accept_it_as_an_extra_root() {
    let server = TlsServer::start();
    assert!(
        get(RootStore::Platform, &[], &server.url()).await.is_err(),
        "the platform store must not know a throwaway certificate either"
    );
    let (status, body) = get(RootStore::Platform, &[server.certificate()], &server.url())
        .await
        .expect("the platform verifier takes extra roots on this host");
    assert_eq!(status, 200);
    assert_eq!(body, support::BODY);
}

/// The two policies are not accidentally the same object: a client that trusts the
/// bundled set must not inherit this host's own store. Proven the only way it can be
/// without a second machine — the bundled client is told to trust *only* the test
/// certificate's issuer and still rejects a second, unrelated server.
#[tokio::test]
async fn an_extra_root_does_not_make_a_bundled_client_trust_everything() {
    let trusted = TlsServer::start();
    let stranger = TlsServer::start();
    let roots = [trusted.certificate()];
    assert!(
        get(RootStore::Bundled, &roots, &trusted.url())
            .await
            .is_ok(),
        "the added root must work"
    );
    assert!(
        get(RootStore::Bundled, &roots, &stranger.url())
            .await
            .is_err(),
        "a different self-signed server must still be refused"
    );
}
