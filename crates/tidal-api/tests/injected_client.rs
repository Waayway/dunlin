//! `tidlers` really sends with the client it was given.
//!
//! The patch in `vendor/tidlers` is two statements and a `OnceLock`, and the way it fails
//! is silent: a `RequestClient` built before the client was installed, or built from a
//! path that bypasses its constructor, keeps reqwest's default and nothing says so until a
//! phone panics inside the TLS verifier. So the proof is a header only the injected client
//! sets, read back off the wire.
//!
//! One test, one process, on purpose: both of the seams this exercises
//! (`tidlers::set_http_client` and `tidlers::set_test_base_url`) are process-wide and
//! first-call-wins, so each test binary gets one arrangement of them.

mod support;

use support::{AuthServer, MARKER_HEADER};

#[tokio::test]
async fn tidlers_sends_with_the_injected_client_and_not_reqwests_default() {
    let server = AuthServer::start_plain();
    tidlers::set_test_base_url(server.base_url()).expect("the first prefix of this process");

    let mut headers = reqwest::header::HeaderMap::new();
    headers.insert(
        MARKER_HEADER,
        reqwest::header::HeaderValue::from_static("yes"),
    );
    let injected = reqwest::Client::builder()
        .default_headers(headers)
        .build()
        .expect("a client with one default header");
    assert!(
        tidlers::set_http_client(injected).is_ok(),
        "nothing else in this process installs a client"
    );

    // Any request through `tidlers` would do; the device-authorization call is the one the
    // login screen makes first.
    let client = tidlers::TidalClient::new(&tidlers::auth::TidalAuth::with_oauth());
    let link = client
        .get_oauth_link()
        .await
        .expect("the local server answers the device-authorization request");
    assert_eq!(link.user_code, "ABCDE");

    let requests = server.requests();
    assert_eq!(requests.len(), 1, "one request, served once");
    assert!(
        requests[0].to_lowercase().contains(MARKER_HEADER),
        "the request did not come from the injected client: {}",
        requests[0].lines().next().unwrap_or_default()
    );
    assert!(
        requests[0].starts_with("POST /v1/oauth2/device_authorization"),
        "the base-URL override sent it somewhere unexpected: {}",
        requests[0].lines().next().unwrap_or_default()
    );

    // The documented contract for a second caller, asserted here rather than in a test of
    // its own so that "who installed first" cannot depend on the order the test harness
    // happens to run two tests in: the installed client stays, and the rejected one comes
    // back whole so a caller can tell which of the two happened.
    let returned = tidlers::set_http_client(reqwest::Client::new())
        .expect_err("the client installed above must win");
    assert!(
        returned.get("http://127.0.0.1:1/").build().is_ok(),
        "the rejected client came back unusable"
    );
}
