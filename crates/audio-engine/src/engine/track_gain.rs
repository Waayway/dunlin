use crate::loudness::LoudnessMeasurement;
use crate::replaygain::ReplayGainInfo;

/// Everything a `Load`/`QueueNext` knows about one track's level: the ReplayGain tags
/// the catalog carried, and the integrated loudness a previous play of this track
/// measured (from the caller's cache — the engine stores nothing itself).
///
/// One struct rather than two command fields because the two are read together, by one
/// decision: [`crate::loudness::track_scale`] prefers the tag, falls back to the
/// measurement, and [`crate::loudness::needs_measuring`] decides from the same pair
/// whether this play has to measure the track at all.
///
/// `Default` is "nothing known about this track" — no tag, nothing measured — which is
/// what the engine's own tests and any caller without a cache hand it.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TrackGain {
    pub tags: Option<ReplayGainInfo>,
    pub measured: Option<LoudnessMeasurement>,
}

impl TrackGain {
    /// A track the catalog had tags for and that nothing has measured.
    pub fn tagged(tags: ReplayGainInfo) -> Self {
        Self {
            tags: Some(tags),
            measured: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_knows_nothing_about_the_track() {
        let gain = TrackGain::default();
        assert_eq!(gain.tags, None);
        assert_eq!(gain.measured, None);
    }

    #[test]
    fn tagged_carries_the_tags_and_no_measurement() {
        let tags = ReplayGainInfo {
            track_gain_db: Some(-4.0),
            ..ReplayGainInfo::default()
        };
        let gain = TrackGain::tagged(tags);
        assert_eq!(gain.tags, Some(tags));
        assert_eq!(gain.measured, None);
    }
}
