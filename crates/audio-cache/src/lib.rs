//! A persistent, size-bounded, least-recently-used cache of complete track audio files
//! (D17/phase 22b). Pure and platform-free — no network, no `app-core`, no TIDAL — so it
//! compiles for Android unchanged, the same way `audio-engine` does; `playback` is the
//! one crate that knows both this and the engine.
//!
//! A cached file is never partial: the only way into the cache is [`AudioCache::promote`],
//! which takes a file that is already known to be a complete download. Nothing here ever
//! names a file after a track's title or artist — see [`key::file_name`].

mod entry;
mod index;
mod key;
mod perms;
mod store;

pub use store::{AudioCache, CacheHit};
