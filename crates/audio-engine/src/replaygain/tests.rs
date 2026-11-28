use super::*;

#[test]
fn no_gain_info_is_a_no_op() {
    let info = ReplayGainInfo::default();
    assert_eq!(linear_scale(&info, &ReplayGainSettings::default()), 1.0);
}

#[test]
fn positive_gain_without_peak_matches_the_db_formula() {
    let info = ReplayGainInfo {
        track_gain_db: Some(6.0),
        ..Default::default()
    };
    let scale = linear_scale(&info, &ReplayGainSettings::default());
    assert!((scale - 10f32.powf(6.0 / 20.0)).abs() < 1e-5);
}

#[test]
fn negative_gain_attenuates() {
    let info = ReplayGainInfo {
        track_gain_db: Some(-6.0),
        ..Default::default()
    };
    let scale = linear_scale(&info, &ReplayGainSettings::default());
    assert!(scale < 1.0);
}

#[test]
fn peak_clips_a_gain_that_would_otherwise_overshoot() {
    let info = ReplayGainInfo {
        track_gain_db: Some(12.0),
        track_peak: Some(0.9),
        ..Default::default()
    };
    let scale = linear_scale(&info, &ReplayGainSettings::default());
    // scale * peak must never exceed 1.0 (no clipping).
    assert!(scale * 0.9 <= 1.0 + 1e-6);
    assert!((scale - 1.0 / 0.9).abs() < 1e-5);
}

#[test]
fn pre_amp_shifts_the_result() {
    let info = ReplayGainInfo {
        track_gain_db: Some(0.0),
        ..Default::default()
    };
    let boosted = linear_scale(
        &info,
        &ReplayGainSettings {
            enabled: true,
            pre_amp_db: 6.0,
            use_album_gain: false,
        },
    );
    let plain = linear_scale(&info, &ReplayGainSettings::default());
    assert!(boosted > plain);
}

#[test]
fn album_gain_preferred_when_requested_and_present() {
    let info = ReplayGainInfo {
        track_gain_db: Some(-10.0),
        album_gain_db: Some(2.0),
        ..Default::default()
    };
    let settings = ReplayGainSettings {
        enabled: true,
        pre_amp_db: 0.0,
        use_album_gain: true,
    };
    let scale = linear_scale(&info, &settings);
    assert!((scale - 10f32.powf(2.0 / 20.0)).abs() < 1e-5);
}

#[test]
fn falls_back_to_track_gain_when_album_gain_missing() {
    let info = ReplayGainInfo {
        track_gain_db: Some(3.0),
        ..Default::default()
    };
    let settings = ReplayGainSettings {
        enabled: true,
        pre_amp_db: 0.0,
        use_album_gain: true,
    };
    let scale = linear_scale(&info, &settings);
    assert!((scale - 10f32.powf(3.0 / 20.0)).abs() < 1e-5);
}

#[test]
fn turning_replay_gain_off_applies_no_gain_at_all() {
    let info = ReplayGainInfo {
        track_gain_db: Some(-7.0),
        album_gain_db: Some(-9.0),
        ..Default::default()
    };
    // Off must not be "the tag plus a 0 dB pre-amp": it is exactly 1.0, i.e. the track
    // as mastered.
    let off = ReplayGainSettings {
        enabled: false,
        pre_amp_db: 6.0,
        use_album_gain: true,
    };
    assert_eq!(linear_scale(&info, &off), 1.0);
    assert!(linear_scale(&info, &ReplayGainSettings::default()) < 1.0);
}
