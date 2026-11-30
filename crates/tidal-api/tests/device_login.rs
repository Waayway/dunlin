//! The device-code login, end to end, against a local server standing in for TIDAL's
//! auth host.
//!
//! The first time anything in this repository has driven that flow. What it exercises:
//! `app_core::Session::start_device_login` and `poll_device_login` as a shell calls them,
//! `TidalSession`'s own state machine and pending-code bookkeeping, `tidlers`' RFC 8628
//! polling loop (including its "HTTP 400 `authorization_pending` is not a failure"
//! handling), the vendored `set_http_client` plumbing, `app_http`'s **Android** root-store
//! policy over a real TLS handshake, `ClientHandle::persist` and the session blob landing
//! in a secret store. Loopback only; no account, no network beyond `127.0.0.1`.
//!
//! One test function, not four: both the HTTP client and the base-URL prefix are
//! process-wide and first-call-wins, and the server answers in sequence (the first device
//! code polls pending-then-successful, the second has expired), so the order is the point
//! and splitting it would make it depend on the harness's scheduling.
//!
//! What it does **not** cover is in the phase report: TIDAL's real servers, drift in their
//! JSON, their real client credentials, and anything at all on a device.

mod support;

use std::sync::Arc;

use app_core::{LoginState, Session};
use app_http::{RootStore, client_builder_with};
use app_store::SecretSessionStore;
use support::{AuthServer, FakeSecrets, USERNAME};
use tidal_api::{BrowserOpener, TidalApiError, TidalSession};

/// The secret-store key the session blob goes under. The platform's to choose; any string
/// does here.
const SESSION_KEY: &str = "tidal-session";

/// A shell that never launches anything. `TidalSession::new` would use the system browser,
/// and a test host has none to open.
struct NoBrowser;

impl BrowserOpener for NoBrowser {
    fn open(&self, _url: &str) -> Result<(), TidalApiError> {
        Ok(())
    }
}

#[tokio::test]
async fn the_device_code_login_runs_against_a_local_tls_server_and_saves_the_session() {
    let server = AuthServer::start_tls();
    tidlers::set_test_base_url(server.base_url()).expect("the first prefix of this process");

    // `RootStore::Bundled` with the server's throwaway certificate as an extra root: the
    // Android policy, exercised on a build host that cannot run Android, which is the
    // whole reason that policy is a value and not a `cfg`. `TidalSession` below calls
    // `tidal_api::install_http_client` itself, but on this host that decides to install
    // nothing (it is not Android), so this client is the one that wins.
    let client = client_builder_with(RootStore::Bundled, &[server.certificate()])
        .expect("the bundled roots plus one")
        .build()
        .expect("a client over the bundled roots");
    assert!(
        tidlers::set_http_client(client).is_ok(),
        "nothing else in this process installs a client"
    );

    let secrets = Arc::new(FakeSecrets::default());
    let session = TidalSession::with_browser_opener(
        Arc::new(SecretSessionStore::new(secrets.clone(), SESSION_KEY)),
        Box::new(NoBrowser),
    );
    assert_eq!(session.state(), LoginState::LoggedOut);
    assert!(
        !secrets.holds(SESSION_KEY),
        "nothing is stored before a login"
    );

    // --- the happy path: a device code, one pending poll, then a token ---

    session
        .start_device_login()
        .await
        .expect("the device-authorization request reaches the local server over TLS");
    assert_eq!(
        session.state(),
        LoginState::AwaitingDeviceCode {
            // `with_scheme` added the scheme TIDAL leaves off its link.
            url: "https://link.tidal.test/ABCDE".to_string(),
            user_code: "ABCDE".to_string(),
        }
    );

    session
        .poll_device_login()
        .await
        .expect("one pending poll then a token");
    assert_eq!(
        session.state(),
        LoginState::LoggedIn {
            user: USERNAME.to_string()
        }
    );
    assert!(
        secrets.holds(SESSION_KEY),
        "the session was not written to the secret store"
    );
    // Asserted by length, not by value: a session blob is not something a test prints.
    assert!(
        secrets.len_of(SESSION_KEY) > 100,
        "the stored session is too short to be one"
    );

    // Three requests so far, and every one of them went where the override sent it.
    let requests = server.requests();
    assert_eq!(requests.len(), 3, "device_authorization + two token polls");
    assert!(requests[0].starts_with("POST /v1/oauth2/device_authorization"));
    assert!(requests[1].starts_with("POST /v1/oauth2/token"));
    assert!(requests[2].starts_with("POST /v1/oauth2/token"));

    // --- the unhappy path: the same flow, with a device code the server calls expired ---

    session
        .start_device_login()
        .await
        .expect("a second device-authorization request");
    let failure = session
        .poll_device_login()
        .await
        .expect_err("an expired device code must not come back as a login");
    let reason = failure.to_string();
    assert!(
        reason.contains("expired_token"),
        "the error lost TIDAL's own reason: {reason}"
    );
    match session.state() {
        LoginState::Failed { reason } => assert!(
            reason.contains("expired_token"),
            "the shell is told nothing useful: {reason}"
        ),
        other => panic!("expected Failed, got {other:?}"),
    }
    assert_eq!(
        server.requests().len(),
        5,
        "the expired code was polled once and not retried in a loop"
    );
}
