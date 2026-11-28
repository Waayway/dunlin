use crate::{DashStream, Quality};

/// Where to read a resolved stream's bytes from: one URL (TIDAL's BTS manifests, every
/// tier up to Lossless) or a DASH segment set (the hi-res tiers). `#[non_exhaustive]`
/// so a later phase can add another shape without breaking downstream matches.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq)]
pub enum StreamSource {
    Url(String),
    Dash(DashStream),
}

/// ReplayGain tags carried by a resolved stream, as read from the catalog/manifest
/// metadata (not audio-engine's own `ReplayGainInfo`, so `app-core` stays free of an
/// `audio-engine` dependency; the `playback` crate maps one to the other).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ReplayGainTags {
    pub track_gain_db: Option<f32>,
    pub track_peak: Option<f32>,
    pub album_gain_db: Option<f32>,
    pub album_peak: Option<f32>,
}

/// What a `StreamResolver` found for one track at one quality preference.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedStream {
    pub source: StreamSource,
    pub quality: Quality,
    pub codec: String,
    pub sample_rate: Option<u32>,
    pub bit_depth: Option<u8>,
    pub replay_gain: Option<ReplayGainTags>,
}

/// The format actually being decoded right now, as reported by the real engine (not the
/// catalog's nominal `Track::quality`) — what the player bar's quality badge shows.
#[derive(Debug, Clone, PartialEq)]
pub struct StreamInfo {
    pub quality: Quality,
    pub codec: String,
    pub sample_rate: Option<u32>,
    pub bit_depth: Option<u8>,
}
