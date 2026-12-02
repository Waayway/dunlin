//! macOS media keys, AirPods/Bluetooth headset buttons and the Control Center Now
//! Playing widget (Windows SMTC is not implemented yet — see `docs/macos-build.md`).
//!
//! Linux already has all of this over MPRIS (`integrations::mpris`), on the session bus,
//! from a thread of its own — `integrations` stays gpui-free on purpose. macOS has no
//! D-Bus: `MPRemoteCommandCenter` and `MPNowPlayingInfoCenter` are AppKit-adjacent
//! singletons that must be driven from the app's main thread, which is why this module
//! lives in `dunlin` rather than in `integrations` (see the phase 10 report's
//! "Media-controls decision" and the follow-up it wrote down).
//!
//! The layering keeps the OS out of the logic, the same way `integrations::mpris` does:
//! [`event::to_mpris_command`] and [`Publisher`] are pure and unit-tested with
//! [`FakeOsMediaControls`]; only `macos` touches an OS API. Every event it produces is
//! routed through `integrations::mpris::{plan, apply}` — the exact same player actions
//! the in-app buttons and the Linux MPRIS handler use, so there is one decision table for
//! "what does Play mean right now", not a second one.

mod diff;
mod error;
mod event;
#[cfg(test)]
mod fake;
mod last_event;
#[cfg(target_os = "macos")]
mod macos;
mod metadata;
mod publisher;
mod runtime;
mod status;

pub use error::OsMediaError;
pub use event::OsMediaEvent;
pub use last_event::LastEventTracker;
pub use metadata::{NowPlaying, PlaybackReport};
pub use runtime::install;
pub use status::OsMediaStatus;

#[cfg(test)]
pub(crate) use fake::FakeOsMediaControls;
pub(crate) use publisher::Publisher;

/// The OS-facing half of this module: metadata and playback go in, [`OsMediaEvent`]s
/// come out through whatever channel the platform's `start()` returned.
///
/// Implementations must only be touched from the thread that created them — on macOS
/// that is gpui's main thread, because Apple's docs say to drive
/// `MPRemoteCommandCenter`/`MPNowPlayingInfoCenter` from there. [`install`] is the only
/// caller and only ever runs on it.
pub trait OsMediaControls: Send {
    fn set_now_playing(&mut self, now_playing: Option<NowPlaying>);
    fn set_playback(&mut self, playback: PlaybackReport);
}
