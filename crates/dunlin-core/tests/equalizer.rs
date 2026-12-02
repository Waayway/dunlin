//! `Core::eq_points`, the one piece of the per-output equalizer surface a graph needs
//! that cannot be worked out from the records themselves (phase 18).

mod support;

use dunlin_core::Core;
use dunlin_core::dto::{BandKind, EqPoint, EqPreset, EqualizerSettings};
use support::SEED;

fn flat() -> EqualizerSettings {
    EqualizerSettings {
        preset: EqPreset::Flat,
        custom_points: Vec::new(),
        preamp_db: 0.0,
        auto_headroom: false,
    }
}

#[test]
fn a_named_preset_resolves_to_its_own_points_not_to_the_curve_kept_behind_it() {
    let core = Core::fake(SEED);
    // The custom curve a listener drew, kept in the record while a named preset plays:
    // one point, which is exactly what the graph must *not* draw while Rock is chosen.
    let settings = EqualizerSettings {
        preset: EqPreset::Rock,
        custom_points: vec![EqPoint {
            kind: BandKind::Peak,
            frequency_hz: 1_000.0,
            gain_db: 6.0,
            q: 1.41,
            enabled: true,
        }],
        ..flat()
    };

    let points = core.eq_points(settings);

    assert_eq!(
        points.len(),
        10,
        "every named preset is the ten ISO centres"
    );
    assert!(
        points.iter().any(|point| point.gain_db != 0.0),
        "Rock is not a flat curve"
    );
}

#[test]
fn custom_resolves_to_the_drawn_curve_and_an_empty_one_still_has_a_handle() {
    let core = Core::fake(SEED);
    let drawn = EqPoint {
        kind: BandKind::LowShelf,
        frequency_hz: 80.0,
        gain_db: -4.0,
        q: 0.7,
        enabled: true,
    };

    let points = core.eq_points(EqualizerSettings {
        preset: EqPreset::Custom,
        custom_points: vec![drawn],
        ..flat()
    });
    assert_eq!(points, vec![drawn]);

    // `ParametricEq::clamped`'s one-point floor: a settings file with no points still
    // gives the screen something to drag, so the graph never has zero handles.
    let empty = core.eq_points(EqualizerSettings {
        preset: EqPreset::Custom,
        ..flat()
    });
    assert_eq!(empty.len(), 1);
    assert_eq!(empty[0].gain_db, 0.0);
}

#[test]
fn the_points_are_what_the_response_curve_is_drawn_from() {
    let core = Core::fake(SEED);
    // Both answers come from `EqualizerSettings::points()`, so a preset whose points are
    // not flat cannot draw a flat curve — the bug this method exists to make impossible.
    let settings = EqualizerSettings {
        preset: EqPreset::Bass,
        ..flat()
    };
    let points = core.eq_points(settings.clone());
    let curve = core.eq_response_curve(settings, 48_000, 64);

    assert!(points.iter().any(|point| point.gain_db > 0.0));
    assert!(
        curve.iter().any(|db| *db > 0.5),
        "Bass boosts, so its curve has to rise somewhere: {curve:?}"
    );
}
