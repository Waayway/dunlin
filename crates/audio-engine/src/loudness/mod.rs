//! Loudness leveling: an EBU R128 (ITU-R BS.1770-4) integrated-loudness meter, and the
//! pure functions that turn one track's measurement — or its ReplayGain tag, which stays
//! first choice — into the single multiplier the engine applies to it.
//!
//! Nothing here touches a buffer on its own: the engine feeds [`LoudnessMeter`] the
//! samples it is already decoding and applies the scale [`track_scale`] returns, exactly
//! as it already does for [`crate::replaygain`].

mod biquad;
mod k_weighting;
mod leveling;
mod measurement;
mod meter;

pub use leveling::{
    DEFAULT_TARGET_LUFS, LevelingSettings, MAX_BOOST_DB, MAX_CUT_DB, measured_scale,
    needs_measuring, track_scale,
};
pub use measurement::LoudnessMeasurement;
pub use meter::LoudnessMeter;

#[cfg(test)]
mod tests;
