//! End-to-end MPRIS test against a real D-Bus session bus.
//!
//! It uses the session bus of whatever desktop (or user service manager) the test runs
//! under, because `DBUS_SESSION_BUS_ADDRESS` is the only way to point zbus at a bus and
//! this workspace forbids `unsafe`, which `std::env::set_var` needs. A host without a
//! session bus — a CI runner, a headless build host — is not a failure: the test says so
//! and returns, which is exactly the case `MprisError::NoSessionBus` exists for.
//!
//! Run it with a private bus if you prefer:
//! `dbus-run-session -- cargo test -p integrations --test mpris_session_bus`.

use std::collections::HashMap;
use std::sync::Arc;
use std::thread::sleep;
use std::time::{Duration, Instant};

use app_core::{PlaybackStatus, Player, PlayerState, TrackDuration};
use app_fakes::FakePlayer;
use integrations::IgnoreWindowControl;
use integrations::NoArtUrls;
use integrations::mpris::{MprisConfig, MprisError, MprisHandle, start};
use mpris_server::zbus::proxy::{Builder as ProxyBuilder, CacheProperties};
use mpris_server::zbus::{Connection, OwnedVariant, Proxy, block_on};

const PLAYER_IFACE: &str = "org.mpris.MediaPlayer2.Player";
const ROOT_IFACE: &str = "org.mpris.MediaPlayer2";
const OBJECT_PATH: &str = "/org/mpris/MediaPlayer2";

struct Fixture {
    player: Arc<FakePlayer>,
    handle: MprisHandle,
    bus_name: String,
}

/// Starts a server on the session bus, or `None` when there is no bus to talk to.
fn fixture(label: &str) -> Option<Fixture> {
    if std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_none() {
        eprintln!("skipped: no DBUS_SESSION_BUS_ADDRESS, so there is no session bus here");
        return None;
    }
    let player = Arc::new(FakePlayer::new());
    block_on(player.load_queue(
        app_fakes::build_tracks(),
        0,
        app_core::PlayContext::None,
        String::new(),
    ))
    .expect("the fake queue loads");

    // A bus name only one process can own, so a parallel test run does not collide.
    let suffix = format!("dunlin.test{}.{label}", std::process::id());
    let config = MprisConfig {
        bus_name_suffix: suffix.clone(),
        ..MprisConfig::default()
    };
    match start(
        player.clone(),
        Arc::new(IgnoreWindowControl),
        Arc::new(NoArtUrls),
        config,
    ) {
        Ok(handle) => Some(Fixture {
            player,
            handle,
            bus_name: format!("org.mpris.MediaPlayer2.{suffix}"),
        }),
        Err(MprisError::NoSessionBus) => {
            eprintln!("skipped: the session bus address is set but unusable");
            None
        }
        Err(err) => panic!("the MPRIS server did not start: {err}"),
    }
}

/// A proxy that reads every property from the server. zbus caches properties by default,
/// which would hide both `Position` (the spec keeps it out of `PropertiesChanged`) and the
/// server going away.
fn proxy<'a>(connection: &'a Connection, fixture: &Fixture, interface: &'a str) -> Proxy<'a> {
    block_on(
        ProxyBuilder::new(connection)
            .destination(fixture.bus_name.clone())
            .path(OBJECT_PATH)
            .interface(interface)
            .cache_properties(CacheProperties::No)
            .build(),
    )
    .expect("the proxy connects")
}

fn wait_for(player: &FakePlayer, done: impl Fn(&PlayerState) -> bool) -> PlayerState {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let state = player.state();
        if done(&state) {
            return state;
        }
        assert!(
            Instant::now() < deadline,
            "the player never reached the expected state: {state:?}"
        );
        sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_client_reads_metadata_and_drives_playback_over_the_bus() {
    let Some(mut fixture) = fixture("transport") else {
        return;
    };
    let connection = block_on(Connection::session()).expect("the session bus connects");
    let player_proxy = proxy(&connection, &fixture, PLAYER_IFACE);
    let root_proxy = proxy(&connection, &fixture, ROOT_IFACE);

    // Root interface: identity, as a desktop widget shows it.
    let identity: String = block_on(root_proxy.get_property("Identity")).expect("Identity reads");
    assert_eq!(identity, "Dunlin");

    // Metadata of the loaded track.
    let track = fixture.player.state().current_track().cloned().unwrap();
    let metadata: HashMap<String, OwnedVariant> =
        block_on(player_proxy.get_property("Metadata")).expect("Metadata reads");
    for key in [
        "mpris:trackid",
        "mpris:length",
        "xesam:title",
        "xesam:artist",
        "xesam:album",
    ] {
        assert!(metadata.contains_key(key), "Metadata is missing {key}");
    }
    assert!(
        format!("{:?}", metadata.get("xesam:title")).contains(&track.title),
        "the title is not in {metadata:?}"
    );

    let status: String =
        block_on(player_proxy.get_property("PlaybackStatus")).expect("PlaybackStatus reads");
    assert_eq!(status, "Stopped");
    assert!(block_on(player_proxy.get_property::<bool>("CanGoNext")).expect("CanGoNext reads"));

    // Transport: the calls a media key or `playerctl` makes.
    block_on(player_proxy.call::<_, _, ()>("Play", &())).expect("Play is accepted");
    let state = wait_for(&fixture.player, |state| {
        state.status == PlaybackStatus::Playing
    });
    assert_eq!(state.queue_index, Some(0));

    block_on(player_proxy.call::<_, _, ()>("PlayPause", &())).expect("PlayPause is accepted");
    wait_for(&fixture.player, |state| {
        state.status == PlaybackStatus::Paused
    });

    block_on(player_proxy.call::<_, _, ()>("Next", &())).expect("Next is accepted");
    wait_for(&fixture.player, |state| state.queue_index == Some(1));

    block_on(player_proxy.call::<_, _, ()>("Seek", &(30_000_000i64,))).expect("Seek is accepted");
    wait_for(&fixture.player, |state| {
        state.position == TrackDuration::from_secs(30)
    });

    // A property write.
    block_on(player_proxy.set_property("Volume", 0.25f64)).expect("Volume is writable");
    let state = wait_for(&fixture.player, |state| (state.volume - 0.25).abs() < 0.001);
    assert_eq!(state.status, PlaybackStatus::Paused);

    // Shuffle and LoopStatus (F-6): both now round-trip over the bus instead of
    // reporting their neutral value no matter what the player is doing.
    block_on(player_proxy.set_property("Shuffle", true)).expect("Shuffle is writable");
    wait_for(&fixture.player, |state| {
        state.shuffle == app_core::ShuffleMode::Tracks
    });
    let shuffle: bool = block_on(player_proxy.get_property("Shuffle")).expect("Shuffle reads");
    assert!(shuffle);

    block_on(player_proxy.set_property("LoopStatus", "Playlist".to_string()))
        .expect("LoopStatus is writable");
    wait_for(&fixture.player, |state| {
        state.repeat == app_core::RepeatMode::All
    });
    let loop_status: String =
        block_on(player_proxy.get_property("LoopStatus")).expect("LoopStatus reads");
    assert_eq!(loop_status, "Playlist");

    // Position, read back over the bus after the seek.
    let position: i64 = block_on(player_proxy.get_property("Position")).expect("Position reads");
    assert_eq!(position, 30_000_000);

    // Stop rewinds and stays paused (the player has no Stop of its own).
    block_on(player_proxy.call::<_, _, ()>("Stop", &())).expect("Stop is accepted");
    wait_for(&fixture.player, |state| {
        state.position == TrackDuration::ZERO
    });

    fixture.handle.shutdown();
}

#[test]
fn shutdown_releases_the_bus_name() {
    let Some(mut fixture) = fixture("shutdown") else {
        return;
    };
    let connection = block_on(Connection::session()).expect("the session bus connects");
    let player_proxy = proxy(&connection, &fixture, PLAYER_IFACE);
    block_on(player_proxy.get_property::<String>("PlaybackStatus")).expect("the server answers");

    fixture.handle.shutdown();

    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if block_on(player_proxy.get_property::<String>("PlaybackStatus")).is_err() {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "the bus name was still served after shutdown"
        );
        sleep(Duration::from_millis(20));
    }
}
