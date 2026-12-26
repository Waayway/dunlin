//! F-15: two concurrent API calls that both hit a 401 against the same (stale) access
//! token must single-flight their forced token refresh into one real network call, not
//! two — see `ClientHandle::force_fresh_token_past`'s own doc comment for the race this
//! guards against (whichever `replace_session` lands last winning, and a refresh-token
//! rotation making the loser's own refresh fail).
//!
//! `f` below reports a 401 only while the client still carries the *original* access
//! token, and succeeds once it carries anything else — the same shape a real catalog
//! call has (401 on a stale token, fine on a fresh one). That is what keeps this test
//! honest regardless of how the two tasks happen to interleave: if they genuinely race,
//! both observe the stale token and both call the forced-refresh path, and only one of
//! them must reach the network; if the scheduler happens to run them one after the
//! other instead, the second one's very first attempt already sees the first one's
//! refreshed token and succeeds without retrying at all. Either way the server must see
//! exactly one refresh.
//!
//! One test, one process, same reason `injected_client.rs` is: `set_test_base_url` is
//! process-wide and first-call-wins.

mod support;

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use app_store::MemoryStore;
use support::RefreshServer;
use tidal_api::ClientHandle;
use tidlers::TidalClient;
use tidlers::auth::TidalAuth;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn two_concurrent_401s_single_flight_the_forced_refresh() {
    let server = RefreshServer::start();
    tidlers::set_test_base_url(server.base_url()).expect("the first prefix of this process");

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("the clock reads after 1970")
        .as_secs();
    let mut auth = TidalAuth::with_oauth();
    auth.refresh_token = Some("not-a-real-refresh-token".to_string());
    // Not due for an opportunistic refresh: only the *forced* refresh that follows a
    // 401 (the finding's own scenario) should ever talk to the server.
    auth.last_refresh_time = Some(now);
    auth.refresh_expiry = Some(86_400);
    let client = TidalClient::new(&auth);
    let original_token = client.session.auth.access_token.clone();
    let handle = Arc::new(ClientHandle::new(client, Arc::new(MemoryStore::new())));

    let tasks: Vec<_> = (0..2)
        .map(|_| {
            let handle = handle.clone();
            let original_token = original_token.clone();
            tokio::spawn(async move {
                handle
                    .call_raw(move |client| {
                        let stale = client.session.auth.access_token == original_token;
                        async move {
                            if stale {
                                Err(tidlers::TidalError::NotAuthenticated)
                            } else {
                                Ok(())
                            }
                        }
                    })
                    .await
            })
        })
        .collect();

    for task in tasks {
        task.await
            .expect("the task did not panic")
            .expect("a retry against the refreshed token succeeds");
    }

    assert_eq!(
        server.refresh_calls(),
        1,
        "two concurrent 401s must single-flight into one real refresh, not two"
    );
}
