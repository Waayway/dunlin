//! ReplayGain as pure functions: gain (dB) + peak -> a linear multiplier,
//! with pre-amp and clipping protection. The engine applies the result as a
//! per-track multiplier; nothing here touches audio buffers directly.

/// Gain/peak pair read from track metadata (TIDAL or local tags).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ReplayGainInfo {
    pub track_gain_db: Option<f32>,
    pub track_peak: Option<f32>,
    pub album_gain_db: Option<f32>,
    pub album_peak: Option<f32>,
}

/// User-facing ReplayGain tuning.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReplayGainSettings {
    /// Off means no tag is applied at all — not the same as a 0 dB pre-amp on top of
    /// a -7 dB album tag, which is why this is a flag and not just `pre_amp_db = 0`.
    pub enabled: bool,
    /// Extra gain (dB) applied on top of the tag, positive or negative.
    pub pre_amp_db: f32,
    /// Prefer album gain over track gain when both are present.
    pub use_album_gain: bool,
}

impl Default for ReplayGainSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            pre_amp_db: 0.0,
            use_album_gain: false,
        }
    }
}

/// Converts gain (dB) + pre-amp into a linear scale, clamped so that
/// `scale * peak` never exceeds 1.0 (no clipping) when a peak is known.
/// Returns `1.0` (no-op) when ReplayGain is off or no usable gain is present.
pub fn linear_scale(info: &ReplayGainInfo, settings: &ReplayGainSettings) -> f32 {
    tag_scale(info, settings).unwrap_or(1.0)
}

/// As [`linear_scale`], but telling "no tag applies here" (`None`) apart from "the tag
/// says leave it alone" (`Some(1.0)`, a 0 dB tag). Only the first of those may fall
/// through to a measured loudness, which is what
/// [`crate::loudness::track_scale`] uses this for.
pub fn tag_scale(info: &ReplayGainInfo, settings: &ReplayGainSettings) -> Option<f32> {
    if !settings.enabled {
        return None;
    }
    let (gain_db, peak) = if settings.use_album_gain {
        (
            info.album_gain_db.or(info.track_gain_db),
            info.album_peak.or(info.track_peak),
        )
    } else {
        (
            info.track_gain_db.or(info.album_gain_db),
            info.track_peak.or(info.album_peak),
        )
    };

    let gain_db = gain_db?;
    let mut scale = 10f32.powf((gain_db + settings.pre_amp_db) / 20.0);

    if let Some(peak) = peak
        && peak > 0.0
    {
        scale = scale.min(1.0 / peak);
    }

    Some(scale.max(0.0))
}

#[cfg(test)]
mod tests;
