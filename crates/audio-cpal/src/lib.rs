//! The desktop audio device for Dunlin: a `cpal` implementation of
//! `audio_engine::sink::AudioSink` plus the device enumeration behind
//! `app_core::AudioDevices`.
//!
//! This crate exists so that `audio-engine` — decoders, DSP, the gapless state machine —
//! carries no platform output library and compiles for Android (phase 8a). Only `dunlin`
//! depends on it; `playback` stays device-free and takes a sink factory.

mod devices;
mod sink;

pub use devices::{CpalDevices, output_device_names};
pub use sink::CpalSink;
