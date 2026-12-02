//! The macOS backend: `souvlaki` 0.9.3's wrapper around `MPRemoteCommandCenter` and
//! `MPNowPlayingInfoCenter` (the `MediaPlayer` framework).
//!
//! **Why `souvlaki` and not hand-written `objc2` bindings.** `objc2-media-player` 0.3.2
//! (the generation matching gpui's own Apple stack — `objc2` 0.6.5, `objc2-foundation`
//! 0.3.2, verified against this workspace's `Cargo.lock`) declares every one of its
//! methods `unsafe fn` (`MPRemoteCommandCenter::playCommand`, `addTargetWithHandler`,
//! `MPNowPlayingInfoCenter::setNowPlayingInfo`, ...). Calling an `unsafe fn` needs an
//! `unsafe` block at the call site, and this workspace forbids that
//! (`Cargo.toml`'s `[workspace.lints.rust] unsafe_code = "forbid"`) for every crate in
//! it, `dunlin` included. So direct `objc2` bindings do not "compile cleanly" here in the
//! sense the brief asked for: they would need an exemption from a lint the owner wants
//! held everywhere. `souvlaki`'s public API
//! (`MediaControls::{new,attach,set_metadata,set_playback}`) is all safe Rust — its own
//! `unsafe` objc message sends live inside the dependency, same as `keepawake` already
//! does for the idle inhibitor (phase 10).
//!
//! **Why `souvlaki` is adoptable now, when phase 10 rejected it.** Phase 10 rejected it
//! for an unrelated reason: nothing in this workspace owned a `MediaControls` pinned to
//! gpui's main thread, which both its macOS and Windows backends require. This module is
//! exactly that owner — [`start`] is only ever called from
//! [`super::runtime::install`], itself only ever called from gpui's main thread (the
//! body of `gpui::application().run(...)` in `main.rs`), which is where Apple's docs say
//! `MPRemoteCommandCenter.sharedCommandCenter`/`MPNowPlayingInfoCenter.defaultCenter`
//! should be driven from.
//!
//! **What was and was not verified here.** This Linux host has no Apple SDK, so nothing
//! in `dunlin` can be linked or run for any Apple target (`scripts/check-desktop-targets.sh`
//! lists `dunlin` as NOT checked, for the same reason `app-ui` is not: gpui's own platform
//! backend needs the Apple SDK). What *was* run: `cargo check --target
//! aarch64-apple-darwin -p souvlaki` as a standalone crate, which passes cleanly (one
//! `block v0.1.6` future-incompatibility warning from a transitive dependency, not an
//! error) — so the crate this file calls into is at least internally consistent Rust for
//! that target. This file itself has never been compiled; it is written to be small and
//! obviously correct rather than merely tested.

use souvlaki::{
    MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig,
};

use super::{NowPlaying, OsMediaControls, OsMediaError, OsMediaEvent, PlaybackReport};
use app_core::PlaybackStatus;

/// Registers with `MPRemoteCommandCenter`/`MPNowPlayingInfoCenter` and returns the
/// controls handle plus the channel its command callbacks feed. Must be called from
/// gpui's main thread; see the module doc.
pub(super) fn start() -> Result<
    (
        Box<dyn OsMediaControls>,
        futures_channel::mpsc::UnboundedReceiver<OsMediaEvent>,
    ),
    OsMediaError,
> {
    let mut controls = MediaControls::new(PlatformConfig {
        display_name: app_ui::APP_NAME,
        // Read by Linux's own MPRIS/D-Bus backend only; this crate's macOS build of
        // `souvlaki` ignores both this and `display_name` entirely (its
        // `MediaControls::new` takes the whole config and does nothing with it).
        dbus_name: "dunlin",
        // Windows-only; macOS has no HWND.
        hwnd: None,
    })
    .map_err(|err| OsMediaError::Backend(format!("{err:?}")))?;

    let (sender, receiver) = futures_channel::mpsc::unbounded();
    controls
        .attach(move |event| {
            if let Some(event) = translate(event) {
                // The receiver is gone only while the app is shutting down, which is
                // exactly when dropping a stray command-center callback is right.
                let _ = sender.unbounded_send(event);
            }
        })
        .map_err(|err| OsMediaError::Backend(format!("{err:?}")))?;

    Ok((Box::new(MacosMediaControls { controls }), receiver))
}

struct MacosMediaControls {
    controls: MediaControls,
}

impl OsMediaControls for MacosMediaControls {
    fn set_now_playing(&mut self, now_playing: Option<NowPlaying>) {
        // `souvlaki` has no "clear Now Playing" call; an empty metadata map is its own
        // way to say nothing is playing, and `set_playback` below still reports Stopped.
        let Some(now_playing) = now_playing else {
            let _ = self.controls.set_metadata(MediaMetadata::default());
            return;
        };
        let _ = self.controls.set_metadata(MediaMetadata {
            title: Some(now_playing.title.as_str()),
            artist: now_playing.artist.as_deref(),
            album: now_playing.album.as_deref(),
            cover_url: now_playing.cover_url.as_deref(),
            duration: now_playing.duration.map(|duration| duration.as_std()),
        });
    }

    fn set_playback(&mut self, playback: PlaybackReport) {
        let progress = Some(MediaPosition(playback.position.as_std()));
        let playback = match playback.status {
            PlaybackStatus::Playing => MediaPlayback::Playing { progress },
            PlaybackStatus::Paused => MediaPlayback::Paused { progress },
            PlaybackStatus::Stopped => MediaPlayback::Stopped,
        };
        let _ = self.controls.set_playback(playback);
    }
}

/// `souvlaki`'s macOS backend only ever wires up `togglePlayPauseCommand`,
/// `playCommand`, `pauseCommand`, `previousTrackCommand`, `nextTrackCommand`,
/// `changePlaybackPositionCommand` and `changeShuffleModeCommand`
/// (`souvlaki::platform::macos::attach_command_handlers`); `Stop`, `Seek`, `SeekBy`,
/// `SetVolume`, `OpenUri`, `Raise` and `Quit` are part of its cross-platform event enum
/// but never actually sent on this platform. All are still matched below (the enum is
/// `#[non_exhaustive]`, so a wildcard arm is required regardless) so a future `souvlaki`
/// upgrade that wires one of them up is a visible choice to make here, not a silent no-op.
fn translate(event: MediaControlEvent) -> Option<OsMediaEvent> {
    match event {
        MediaControlEvent::Play => Some(OsMediaEvent::Play),
        MediaControlEvent::Pause => Some(OsMediaEvent::Pause),
        MediaControlEvent::Toggle => Some(OsMediaEvent::Toggle),
        MediaControlEvent::Next => Some(OsMediaEvent::Next),
        MediaControlEvent::Previous => Some(OsMediaEvent::Previous),
        MediaControlEvent::Stop => Some(OsMediaEvent::Stop),
        MediaControlEvent::SetPosition(MediaPosition(position)) => {
            Some(OsMediaEvent::SetPosition(position.into()))
        }
        _ => None,
    }
}
