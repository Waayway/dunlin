//! The other half of the proof: without the server's root, the same login fails — with a
//! certificate error, and without a panic.
//!
//! A test binary of its own because the injected client and the base-URL prefix are both
//! process-wide and first-call-wins, so "the client that trusts the test server" and "the
//! client that does not" cannot live in one process. Together with `device_login.rs` this
//! rules out the two ways a green TLS test lies: that nothing is verified, and that
//! nothing is trusted.
//!
//! The panic matters as much as the error. `rustls-platform-verifier` is reached by any
//! reqwest client that adds no root of its own, and on Android its `global()` is an
//! `.expect(...)` — so the failure mode this whole phase is about is not a refused
//! handshake but a process that dies inside the TLS verifier. A refused handshake that
//! comes back as `Err` is the shape the app can show a user.

mod support;

use std::sync::Arc;

use app_core::{LoginState, Session};
use app_http::{RootStore, client_builder_with};
use app_store::SecretSessionStore;
use support::{AuthServer, FakeSecrets};
use tidal_api::{BrowserOpener, TidalApiError, TidalSession};

const SESSION_KEY: &str = "tidal-session";

struct NoBrowser;

impl BrowserOpener for NoBrowser {
    fn open(&self, _url: &str) -> Result<(), TidalApiError> {
        Ok(())
    }
}

/// Every message in an error's `source` chain, lowercased. The wording belongs to reqwest
/// and rustls, so this asserts on its shape and not on a sentence either of them could
/// reword in a patch release.
fn chain(error: &dyn std::error::Error) -> String {
    let mut text = error.to_string();
    let mut source = error.source();
    while let Some(next) = source {
        text.push_str(" / ");
        text.push_str(&next.to_string());
        source = next.source();
    }
    text.to_lowercase()
}

#[tokio::test]
async fn an_untrusted_server_fails_the_login_with_a_certificate_error_and_no_panic() {
    let server = AuthServer::start_tls();
    tidlers::set_test_base_url(server.base_url()).expect("the first prefix of this process");

    // The same policy `device_login.rs` uses — Android's — but with no extra root, so the
    // server's throwaway certificate is signed by an authority this client has never heard
    // of. Nothing else about the client, the server or the flow differs.
    let client = client_builder_with(RootStore::Bundled, &[])
        .expect("the bundled roots")
        .build()
        .expect("a client over the bundled roots");
    assert!(tidlers::set_http_client(client.clone()).is_ok());

    let secrets = Arc::new(FakeSecrets::default());
    let session = TidalSession::with_browser_opener(
        Arc::new(SecretSessionStore::new(secrets.clone(), SESSION_KEY)),
        Box::new(NoBrowser),
    );

    let failure = session
        .start_device_login()
        .await
        .expect_err("a certificate no authority signed must not be accepted");
    assert!(!failure.to_string().is_empty(), "the failure says nothing");
    // The flow did not half-happen: no state change, nothing stored, no device code to
    // poll (so a shell that polls anyway gets a clean refusal rather than a hang).
    assert_eq!(session.state(), LoginState::LoggedOut);
    assert!(!secrets.holds(SESSION_KEY));
    assert!(session.poll_device_login().await.is_err());
    assert!(
        server.requests().is_empty(),
        "the handshake failed, so no HTTP request was ever served"
    );

    // Why it failed. `tidlers` collapses a reqwest error to "failed to do request" by the
    // time `TidalSession` sees it, so the cause is read off the same client directly
    // rather than guessed at from that string.
    let direct = client
        .post(format!(
            "{}/v1/oauth2/device_authorization",
            server.base_url()
        ))
        .send()
        .await
        .expect_err("the same client, the same server, the same refusal");
    let text = chain(&direct);
    assert!(
        text.contains("certificate") || text.contains("unknownissuer") || text.contains("tls"),
        "the handshake failed for some reason other than the certificate: {text}"
    );
}
