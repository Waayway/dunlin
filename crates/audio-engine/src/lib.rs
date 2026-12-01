//! Pure audio library for Dunlin: decode, resample, mix and transport.
//! No TIDAL, no gpui, no tokio, and no platform output device — `playback`
//! implements `app_core::Player` on top of this crate's `Engine`, and the
//! device arrives through the engine's `sink_factory` (`audio-cpal` on
//! desktop). That is what lets this crate compile for Android unchanged.

pub mod engine;
pub mod equalizer;
pub mod error;
pub mod loudness;
pub mod replaygain;
pub mod sink;
pub mod source;
pub mod speed;

mod biquad;
mod decoder;
mod rates;
mod resampler;

pub use decoder::{AudioBuffer, Decoder, TrackFormat};
pub use error::{AudioError, SinkError};
pub use rates::RateSet;
pub use resampler::Resampler;
pub use speed::{MAX_SPEED, MIN_SPEED, NORMAL_SPEED, clamp_speed};
