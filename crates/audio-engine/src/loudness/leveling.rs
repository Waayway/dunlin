use super::measurement::LoudnessMeasurement;
use crate::replaygain::{self, ReplayGainInfo, ReplayGainSettings};

/// User-facing loudness-leveling tuning: normalise every track that has no ReplayGain
/// tag towards `target_lufs`, measuring it as it plays.
///
/// Off by default — a fresh install levels exactly what it levelled before this existed,
/// which is "whatever TIDAL tagged" — and a flag rather than "target = 0": turning it
/// off has to mean "apply nothing", not "aim at 0 LUFS".
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LevelingSettings {
    pub enabled: bool,
    pub target_lufs: f32,
}

/// -14 LUFS, what the streaming services settled on (and the owner's answer for this
/// item). Louder than broadcast's -23 LUFS, which would make a pop album sound timid.
pub const DEFAULT_TARGET_LUFS: f32 = -14.0;

/// How far a measurement may push a track up or down. The floor only guards against a
/// nonsense measurement; the ceiling is the real limit — a boost beyond this on a track
/// whose peak leaves room for it is a mastering decision, not leveling.
pub const MAX_BOOST_DB: f32 = 12.0;
pub const MAX_CUT_DB: f32 = -30.0;

impl Default for LevelingSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            target_lufs: DEFAULT_TARGET_LUFS,
        }
    }
}

/// The one per-track multiplier the engine applies, in the order the owner asked for:
///
/// 1. a usable ReplayGain tag, if the catalog had one and ReplayGain is on — tags stay
///    first choice, so a TIDAL-tagged track sounds the same as it did before leveling
///    existed;
/// 2. otherwise a measurement of this track from a previous play, if leveling is on;
/// 3. otherwise `1.0`, the track as mastered.
///
/// Never both: a tagged track is not also pulled towards the target, which would double
/// up two normalisations that disagree by a dB or two.
pub fn track_scale(
    tags: Option<&ReplayGainInfo>,
    measured: Option<&LoudnessMeasurement>,
    replay_gain: &ReplayGainSettings,
    leveling: &LevelingSettings,
) -> f32 {
    if let Some(scale) = tags.and_then(|tags| replaygain::tag_scale(tags, replay_gain)) {
        return scale;
    }
    if leveling.enabled
        && let Some(measured) = measured
    {
        return measured_scale(measured, leveling);
    }
    1.0
}

/// Whether this track still has to be measured while it plays: leveling is on, no tag
/// applies to it, and nothing was measured for it before. False for every track when
/// leveling is off, which is what keeps the measurement off the playback thread for
/// anyone who has not asked for it.
pub fn needs_measuring(
    tags: Option<&ReplayGainInfo>,
    measured: Option<&LoudnessMeasurement>,
    replay_gain: &ReplayGainSettings,
    leveling: &LevelingSettings,
) -> bool {
    leveling.enabled
        && measured.is_none()
        && tags
            .and_then(|tags| replaygain::tag_scale(tags, replay_gain))
            .is_none()
}

/// Turns a measurement into a linear multiplier: the difference between the measured
/// loudness and the target, clamped to [`MAX_CUT_DB`]..=[`MAX_BOOST_DB`] and then held
/// below `1 / peak` so a boost can never clip a track that was already near full scale.
pub fn measured_scale(measured: &LoudnessMeasurement, leveling: &LevelingSettings) -> f32 {
    if !measured.integrated_lufs.is_finite() || !leveling.target_lufs.is_finite() {
        return 1.0;
    }
    let gain_db = (leveling.target_lufs - measured.integrated_lufs).clamp(MAX_CUT_DB, MAX_BOOST_DB);
    let mut scale = 10f32.powf(gain_db / 20.0);
    if measured.peak.is_finite() && measured.peak > 0.0 {
        scale = scale.min(1.0 / measured.peak);
    }
    scale.max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn measured(lufs: f32, peak: f32) -> LoudnessMeasurement {
        LoudnessMeasurement {
            integrated_lufs: lufs,
            peak,
        }
    }

    fn on() -> LevelingSettings {
        LevelingSettings {
            enabled: true,
            ..LevelingSettings::default()
        }
    }

    #[test]
    fn the_default_is_off_and_aims_at_minus_fourteen() {
        let default = LevelingSettings::default();
        assert!(!default.enabled);
        assert_eq!(default.target_lufs, -14.0);
    }

    #[test]
    fn a_loud_track_is_turned_down_to_the_target() {
        // -8 LUFS, target -14: 6 dB down.
        let scale = measured_scale(&measured(-8.0, 0.5), &on());
        assert!((20.0 * scale.log10() + 6.0).abs() < 0.01, "{scale}");
    }

    #[test]
    fn a_quiet_track_is_turned_up_only_as_far_as_its_peak_allows() {
        // -20 LUFS wants +6 dB, but a peak of 0.9 only has ~0.9 dB of room.
        let scale = measured_scale(&measured(-20.0, 0.9), &on());
        assert!((scale - 1.0 / 0.9).abs() < 1e-6, "{scale}");
        // With room to spare the full +6 dB is applied.
        let roomy = measured_scale(&measured(-20.0, 0.1), &on());
        assert!((20.0 * roomy.log10() - 6.0).abs() < 0.01, "{roomy}");
    }

    #[test]
    fn an_absurd_measurement_cannot_produce_an_absurd_gain() {
        let huge = measured_scale(&measured(-90.0, 0.0), &on());
        assert!((20.0 * huge.log10() - MAX_BOOST_DB).abs() < 0.01, "{huge}");
        let tiny = measured_scale(&measured(40.0, 1.0), &on());
        assert!((20.0 * tiny.log10() - MAX_CUT_DB).abs() < 0.01, "{tiny}");
        assert_eq!(measured_scale(&measured(f32::NAN, 0.5), &on()), 1.0);
        assert_eq!(
            measured_scale(
                &measured(-8.0, 0.5),
                &LevelingSettings {
                    enabled: true,
                    target_lufs: f32::NAN
                }
            ),
            1.0
        );
    }

    #[test]
    fn a_tag_wins_over_a_measurement() {
        let tags = ReplayGainInfo {
            track_gain_db: Some(-3.0),
            ..ReplayGainInfo::default()
        };
        let scale = track_scale(
            Some(&tags),
            Some(&measured(-8.0, 0.5)),
            &ReplayGainSettings::default(),
            &on(),
        );
        assert!(
            (20.0 * scale.log10() + 3.0).abs() < 0.01,
            "the -3 dB tag should have been applied, not the -6 dB measurement: {scale}"
        );
        assert!(
            !needs_measuring(Some(&tags), None, &ReplayGainSettings::default(), &on()),
            "a tagged track is never measured"
        );
    }

    #[test]
    fn a_measurement_is_used_only_when_no_tag_applies() {
        let measurement = measured(-8.0, 0.5);
        let rg = ReplayGainSettings::default();
        // No tags at all.
        let untagged = track_scale(None, Some(&measurement), &rg, &on());
        assert!((20.0 * untagged.log10() + 6.0).abs() < 0.01, "{untagged}");
        // Tags present but empty (TIDAL returned zeroes), so nothing to apply.
        let empty = ReplayGainInfo::default();
        let hollow = track_scale(Some(&empty), Some(&measurement), &rg, &on());
        assert!((20.0 * hollow.log10() + 6.0).abs() < 0.01, "{hollow}");
        assert!(needs_measuring(Some(&empty), None, &rg, &on()));
        // ReplayGain switched off is also "no tag applies": leveling still levels.
        let rg_off = ReplayGainSettings {
            enabled: false,
            ..rg
        };
        let tagged = ReplayGainInfo {
            track_gain_db: Some(-3.0),
            ..ReplayGainInfo::default()
        };
        let levelled = track_scale(Some(&tagged), Some(&measurement), &rg_off, &on());
        assert!((20.0 * levelled.log10() + 6.0).abs() < 0.01, "{levelled}");
    }

    #[test]
    fn nothing_is_applied_or_measured_while_leveling_is_off() {
        let off = LevelingSettings::default();
        let rg = ReplayGainSettings::default();
        assert_eq!(
            track_scale(None, Some(&measured(-8.0, 0.5)), &rg, &off),
            1.0
        );
        assert!(!needs_measuring(None, None, &rg, &off));
        // On, but nothing measured yet: the first play is the measuring play.
        assert_eq!(track_scale(None, None, &rg, &on()), 1.0);
        assert!(needs_measuring(None, None, &rg, &on()));
        // On and already measured: no second measurement.
        assert!(!needs_measuring(
            None,
            Some(&measured(-8.0, 0.5)),
            &rg,
            &on()
        ));
    }
}
