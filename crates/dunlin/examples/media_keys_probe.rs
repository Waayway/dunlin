//! A standalone probe for macOS media keys, independent of `dunlin`'s own `os_media`
//! wiring (there is no `dunlin` library target to share code with anyway — this
//! deliberately re-does the small amount of `souvlaki`/gpui setup
//! `crates/dunlin/src/os_media/macos.rs` does, so a failure here can only be `souvlaki`,
//! macOS itself, or the bundle/binary situation, never anything `dunlin`'s own `Player`,
//! settings or UI code does).
//!
//! Registers `souvlaki`'s `MPRemoteCommandCenter`/`MPNowPlayingInfoCenter` wrapper from
//! gpui's main run loop (no window), publishes one fake Now Playing item ("Dunlin probe",
//! Playing, 0:10 of 3:00), and prints every event it receives with a timestamp relative to
//! its own start, plus what it published. Run:
//!
//! ```sh
//! cargo run --example media_keys_probe -p dunlin
//! ```
//!
//! Then press F7/F8/F9 (or Fn+F7/F8/F9) and a connected headset's buttons. Three outcomes,
//! and what each means, are in `docs/macos-build.md`'s "Media keys probe" section:
//!
//! - nothing prints here, and Control Center shows nothing for "Dunlin probe" -> a
//!   **registration** problem (`souvlaki`/macOS never accepted the registration).
//! - Control Center shows "Dunlin probe", but pressing the keys prints nothing here -> a
//!   **routing** problem (macOS is not giving this process the keys at all — see the
//!   "who else might be grabbing the keys" section).
//! - pressing the keys DOES print here -> `souvlaki` and macOS both work; the real app's
//!   own wiring (`crates/dunlin/src/os_media`) is what to look at next.
//!
//! macOS only. Every other OS prints one line and exits, the same "not applicable" shape
//! `dunlin`'s own `os_media::OsMediaStatus::NotApplicable` reports there.

#[cfg(not(target_os = "macos"))]
fn main() {
    println!(
        "media_keys_probe only does anything on macOS; this process is {}. See \
         docs/macos-build.md.",
        std::env::consts::OS
    );
}

#[cfg(target_os = "macos")]
fn main() {
    use std::time::{Duration, Instant};

    use gpui::App;
    use souvlaki::{
        MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition,
        PlatformConfig,
    };

    fn log(start: Instant, message: impl std::fmt::Display) {
        println!("[+{:.3}s] {message}", start.elapsed().as_secs_f64());
    }

    let start = Instant::now();

    gpui::application().run(move |cx: &mut App| {
        gpui::init(cx);
        cx.set_app_identity(app_ui::brand::BUNDLE_ID, app_ui::APP_NAME);
        log(
            start,
            format_args!(
                "media_keys_probe: souvlaki 0.9.3, thread {:?}, bundle id {}, display name {}",
                std::thread::current().id(),
                app_ui::brand::BUNDLE_ID,
                app_ui::APP_NAME,
            ),
        );

        let mut controls = match MediaControls::new(PlatformConfig {
            display_name: app_ui::APP_NAME,
            dbus_name: "dunlin-probe",
            hwnd: None,
        }) {
            Ok(controls) => controls,
            Err(err) => {
                log(
                    start,
                    format_args!("MediaControls::new failed: {err:?} (registration problem)"),
                );
                cx.quit();
                return;
            }
        };

        if let Err(err) = controls.attach(move |event: MediaControlEvent| {
            log(start, format_args!("received: {event:?}"));
        }) {
            log(
                start,
                format_args!("controls.attach failed: {err:?} (registration problem)"),
            );
            cx.quit();
            return;
        }
        log(
            start,
            "attach succeeded: registered with MPRemoteCommandCenter",
        );

        let metadata = MediaMetadata {
            title: Some("Dunlin probe"),
            artist: Some("media_keys_probe"),
            album: Some("crates/dunlin/examples/media_keys_probe.rs"),
            cover_url: None,
            duration: Some(Duration::from_secs(180)),
        };
        log(start, format_args!("publishing metadata: {metadata:?}"));
        if let Err(err) = controls.set_metadata(metadata) {
            log(start, format_args!("set_metadata failed: {err:?}"));
        }

        let playback = MediaPlayback::Playing {
            progress: Some(MediaPosition(Duration::from_secs(10))),
        };
        log(start, format_args!("publishing playback: {playback:?}"));
        if let Err(err) = controls.set_playback(playback) {
            log(start, format_args!("set_playback failed: {err:?}"));
        }

        log(
            start,
            "ready: press F7/F8/F9 or a headset's buttons, and check Control Center's Now \
             Playing widget (Ctrl+C here when done)",
        );

        // Kept alive for the run loop's whole life on purpose: souvlaki's cross-platform
        // `Drop for MediaControls` calls `detach()`, which disables and removes every
        // command from MPRemoteCommandCenter (see `os_media/macos.rs`'s module doc) — so
        // dropping this, even once, would undo the registration this probe exists to test.
        std::mem::forget(controls);
    });
}
