//! Pure audio library for Dunlin: decode, resample, output and transport.
//! No TIDAL, no gpui, no tokio — phase 2b implements `app_core::Player` on
//! top of this crate's `Engine`.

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
mod resampler;

pub use decoder::{AudioBuffer, Decoder, TrackFormat};
pub use error::{AudioError, SinkError};
pub use resampler::Resampler;
pub use speed::{MAX_SPEED, MIN_SPEED, NORMAL_SPEED, clamp_speed};
