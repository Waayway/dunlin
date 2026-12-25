//! Playlist-aware radio: the seed is the **whole queue** (its artists, albums and era,
//! weighted towards the tracks played most recently), not only the last track, and the
//! ranking of the candidates TIDAL hands back is ours.
//!
//! Everything here is pure and synchronous: the candidates arrive through
//! [`app_core::RadioSource`] (`tidal-api` for real, `app-fakes` in tests and
//! screenshots), and this crate only decides what a station made of them looks like.

mod build;
#[cfg(test)]
mod fixtures;
mod score;
mod seed;
mod station;
mod weight;

pub use build::{SEED_TRACKS, build_station};
pub use score::score;
pub use seed::RadioSeed;
pub use station::{StationLimits, station};
pub use weight::{RECENCY_HALF_LIFE, recency_weights};
