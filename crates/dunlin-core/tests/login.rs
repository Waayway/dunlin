//! The login flow, driven headlessly against the fake session.

mod support;

use dunlin_core::Core;
use dunlin_core::dto::{LoginStatus, PlaySource};
use support::{ALBUM, SEED, run};

#[test]
fn a_fresh_core_is_signed_out() {
    let core = Core::fake(SEED);
    assert_eq!(core.login_status(), LoginStatus::LoggedOut);
}

#[test]
fn the_device_code_flow_walks_from_signed_out_to_signed_in() {
    let core = Core::fake(SEED);

    run(core.start_device_login()).expect("the fake session starts a device login");
    let LoginStatus::AwaitingDeviceCode { url, user_code } = core.login_status() else {
        panic!("expected a device code, got {:?}", core.login_status());
    };
    assert!(!url.is_empty(), "the user has to be told where to go");
    assert!(!user_code.is_empty(), "and what to type there");

    run(core.poll_device_login()).expect("one poll finishes the fake login");
    assert!(matches!(core.login_status(), LoginStatus::LoggedIn { .. }));
}

#[test]
fn the_browser_flow_hands_the_redirect_back() {
    let core = Core::fake(SEED);

    run(core.start_login()).expect("the fake session starts a browser login");
    let LoginStatus::AwaitingBrowser { url } = core.login_status() else {
        panic!("expected a browser URL, got {:?}", core.login_status());
    };
    assert!(url.starts_with("https://"), "{url} is not openable");

    run(core.finish_login("dunlin://callback?code=fake".to_string())).expect("the redirect lands");
    assert!(matches!(core.login_status(), LoginStatus::LoggedIn { .. }));
}

#[test]
fn signing_out_goes_back_to_the_start() {
    let core = Core::fake(SEED);
    run(core.poll_device_login()).expect("signed in");
    run(core.logout()).expect("signed out");
    assert_eq!(core.login_status(), LoginStatus::LoggedOut);
}

/// D26: signing out must not leave the player bar going on showing (or playing) the
/// track from the account that just left — a shared-machine privacy concern, same as
/// the audio cache clear right next to this call.
#[test]
fn signing_out_stops_and_clears_whatever_was_playing() {
    let core = Core::fake(SEED);
    run(core.poll_device_login()).expect("signed in");
    run(core.play(PlaySource::Album {
        id: ALBUM.to_string(),
        start_at: None,
    }))
    .expect("the fixture album plays");
    assert!(core.player_state().current.is_some());

    run(core.logout()).expect("signed out");

    let snapshot = core.player_state();
    assert!(
        snapshot.current.is_none(),
        "nothing should keep showing as playing once signed out"
    );
    assert!(snapshot.context_queue.is_empty());
}

#[test]
fn restoring_a_session_is_not_an_error_when_there_is_none() {
    let core = Core::fake(SEED);
    run(core.restore_session()).expect("nothing saved is not a failure");
}
