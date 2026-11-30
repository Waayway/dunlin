use serde::{Deserialize, Serialize};

/// One track's measured loudness, as the app stores and passes it around: EBU R128
/// integrated loudness in LUFS plus the sample peak that says how much of a positive
/// gain fits before the output clips.
///
/// `app-core`'s own type, not `audio-engine`'s `LoudnessMeasurement`, for the same reason
/// [`crate::ReplayGainTags`] is not `ReplayGainInfo`: `audio-engine` stays free of a
/// dependency on this crate (and of `serde`), and `playback` maps one to the other.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TrackLoudness {
    pub integrated_lufs: f32,
    pub peak: f32,
}

/// The widest loudness worth storing. Nothing real measures outside this: -70 LUFS is
/// R128's own absolute gate (below it, a block is silence) and nothing mastered reaches
/// 0 LUFS. A value outside the range — or a NaN from a hand-edited cache file — is
/// dropped rather than fed into a gain.
const MIN_LUFS: f32 = -70.0;
const MAX_LUFS: f32 = 0.0;

impl TrackLoudness {
    pub fn new(integrated_lufs: f32, peak: f32) -> Self {
        Self {
            integrated_lufs,
            peak,
        }
    }

    /// Whether this measurement can be used at all. The cache checks it on the way in
    /// *and* on the way out, so neither a bad measurement nor a hand-edited file can put
    /// a NaN into the playback path.
    pub fn is_usable(&self) -> bool {
        self.integrated_lufs.is_finite()
            && self.peak.is_finite()
            && self.peak >= 0.0
            && (MIN_LUFS..=MAX_LUFS).contains(&self.integrated_lufs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_real_measurement_is_usable() {
        assert!(TrackLoudness::new(-9.03, 0.5).is_usable());
        assert!(TrackLoudness::new(-70.0, 0.0).is_usable());
        assert!(TrackLoudness::new(0.0, 1.0).is_usable());
    }

    #[test]
    fn nonsense_is_not_usable() {
        assert!(!TrackLoudness::new(f32::NAN, 0.5).is_usable());
        assert!(!TrackLoudness::new(-9.0, f32::NAN).is_usable());
        assert!(!TrackLoudness::new(-9.0, -1.0).is_usable());
        assert!(!TrackLoudness::new(-120.0, 0.5).is_usable());
        assert!(!TrackLoudness::new(12.0, 0.5).is_usable());
    }

    #[test]
    fn round_trips_through_json() {
        let loudness = TrackLoudness::new(-9.03, 0.5);
        let text = serde_json::to_string(&loudness).unwrap();
        assert_eq!(
            serde_json::from_str::<TrackLoudness>(&text).unwrap(),
            loudness
        );
    }
}
