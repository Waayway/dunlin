//! The volume curve: slider **position** <-> **dB** <-> linear **gain**.
//!
//! Three units, one convention, because mixing them up is the classic volume bug:
//!
//! - **position** (`0.0..=1.0`) is what the user moves and what is persisted. Nothing
//!   else in the app speaks it: it only exists between the slider, the readout and the
//!   settings file.
//! - **dB** is what the readout shows. `FLOOR_DB` (-60 dB) at the bottom of the audible
//!   range, `0.0` (unity) at the top — the app never amplifies above unity.
//! - **gain** is the linear amplitude multiplier the audio engine applies, and what
//!   `Player::set_volume`, `PlayerState::volume` and the MPRIS `Volume` property hold
//!   (MPRIS's property is linear 0..1 by spec, so that boundary needs no conversion at
//!   all — only the UI converts).
//!
//! The curve is a straight line in dB: `db = FLOOR_DB * (1 - position)`. Equal slider
//! distance is then equal dB, which is what "logarithmic" means to an ear — the first
//! 30 % of the travel covers gain 0.001..0.014 and the last 30 % covers 0.25..1.0.
//! Position 0 is exact silence (gain 0, not -60 dB), so mute is true silence; the step
//! from silence to the -60 dB floor is a 0.001 amplitude jump, inaudible at any sane
//! output level, which is why no quiet-end taper is layered on top (a taper would make
//! the inverse non-trivial and buy nothing you can hear).

/// The bottom of the audible range: position just above 0 is -60 dB.
pub const FLOOR_DB: f32 = -60.0;

/// What a fresh install starts at: -18 dB, loud enough to hear and quiet enough not to
/// startle, with room above it for the rest of the slider.
pub const DEFAULT_POSITION: f32 = 0.7;

/// One arrow-key step on the slider (about 1.2 dB), and the larger Shift step (3 dB).
pub const STEP: f32 = 0.02;
pub const STEP_LARGE: f32 = 0.05;

/// Forces anything — a hand-edited settings file, a NaN out of a division, an MPRIS
/// caller — into `0.0..=1.0`. NaN becomes silence rather than full volume: a broken
/// number must never blast the user.
pub fn clamp_position(position: f32) -> f32 {
    if position.is_nan() {
        0.0
    } else {
        position.clamp(0.0, 1.0)
    }
}

/// The dB value a position stands for, or `None` for silence (position 0), which has no
/// dB value at all (-inf).
pub fn position_to_db(position: f32) -> Option<f32> {
    let position = clamp_position(position);
    if position <= 0.0 {
        return None;
    }
    Some(FLOOR_DB * (1.0 - position))
}

/// The linear amplitude multiplier for a position: 0 at silence, 1 at unity.
pub fn position_to_gain(position: f32) -> f32 {
    match position_to_db(position) {
        None => 0.0,
        Some(db) => db_to_gain(db),
    }
}

/// `10^(db/20)` — amplitude, not power, so -6 dB is half the amplitude.
pub fn db_to_gain(db: f32) -> f32 {
    let gain = 10.0_f32.powf(db / 20.0);
    if gain.is_finite() {
        gain.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// `20*log10(gain)`, or `None` for silence — the inverse of [`db_to_gain`].
pub fn gain_to_db(gain: f32) -> Option<f32> {
    if gain.is_nan() || gain <= 0.0 {
        return None;
    }
    let db = 20.0 * gain.clamp(0.0, 1.0).log10();
    db.is_finite().then_some(db)
}

/// The inverse of [`position_to_gain`]: where a linear gain sits on the slider. Used for
/// everything that hands us a gain rather than a position — `PlayerState::volume` (which
/// the player bar reads back) and an incoming MPRIS `Volume`. Anything at or below the
/// -60 dB floor lands on 0 (silence), so the slider never shows a position the user
/// cannot reach by dragging.
pub fn gain_to_position(gain: f32) -> f32 {
    match gain_to_db(gain) {
        None => 0.0,
        Some(db) => clamp_position(1.0 - db / FLOOR_DB),
    }
}

/// `position` moved by `delta` (an arrow key or a wheel notch), clamped into range.
pub fn nudge_position(position: f32, delta: f32) -> f32 {
    if delta.is_nan() {
        return clamp_position(position);
    }
    clamp_position(clamp_position(position) + delta)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The table the brief asks for: a straight -60 dB line, so a quarter of the travel
    /// is 15 dB.
    #[test]
    fn the_curve_matches_the_documented_table() {
        let cases = [
            (0.0, None, 0.0),
            (0.25, Some(-45.0), 0.005_623_413),
            (0.5, Some(-30.0), 0.031_622_776),
            (0.75, Some(-15.0), 0.177_827_94),
            (1.0, Some(0.0), 1.0),
        ];
        for (position, db, gain) in cases {
            assert_eq!(position_to_db(position), db, "dB at {position}");
            assert!(
                (position_to_gain(position) - gain).abs() < 1e-6,
                "gain at {position}: {} is not {gain}",
                position_to_gain(position)
            );
        }
        // Just above silence is the floor, not silence.
        let lowest = position_to_db(0.01).expect("0.01 is audible, not silence");
        assert!((lowest - -59.4).abs() < 1e-4, "0.01 -> {lowest} dB");
        assert!((position_to_gain(0.01) - 0.001_071_519).abs() < 1e-7);
    }

    #[test]
    fn position_zero_is_true_silence_and_one_is_unity() {
        assert_eq!(position_to_gain(0.0), 0.0);
        assert_eq!(position_to_db(0.0), None);
        assert_eq!(position_to_gain(1.0), 1.0);
        assert_eq!(position_to_db(1.0), Some(0.0));
    }

    #[test]
    fn gain_never_exceeds_unity_however_it_is_asked_for() {
        assert_eq!(position_to_gain(4.0), 1.0);
        assert_eq!(db_to_gain(12.0), 1.0);
        assert_eq!(gain_to_position(4.0), 1.0);
    }

    #[test]
    fn gain_is_strictly_increasing_across_the_whole_slider() {
        let mut previous = -1.0;
        for step in 0..=1000 {
            let gain = position_to_gain(step as f32 / 1000.0);
            assert!(
                gain > previous,
                "gain must rise with the position: {gain} after {previous} at step {step}"
            );
            previous = gain;
        }
        assert_eq!(previous, 1.0);
    }

    #[test]
    fn position_survives_the_round_trip_through_gain() {
        for step in 0..=100 {
            let position = step as f32 / 100.0;
            let back = gain_to_position(position_to_gain(position));
            assert!(
                (back - position).abs() < 1e-4,
                "{position} came back as {back}"
            );
        }
    }

    #[test]
    fn a_gain_at_or_below_the_floor_is_silence_on_the_slider() {
        assert_eq!(gain_to_position(0.0), 0.0);
        assert_eq!(gain_to_position(db_to_gain(FLOOR_DB)), 0.0);
        assert_eq!(gain_to_position(1e-9), 0.0);
        assert!(gain_to_position(db_to_gain(-59.0)) > 0.0);
    }

    #[test]
    fn a_broken_number_is_silence_not_full_volume() {
        assert_eq!(clamp_position(f32::NAN), 0.0);
        assert_eq!(position_to_gain(f32::NAN), 0.0);
        assert_eq!(gain_to_position(f32::NAN), 0.0);
        assert_eq!(gain_to_db(f32::NAN), None);
        assert_eq!(position_to_gain(f32::NEG_INFINITY), 0.0);
        assert_eq!(position_to_gain(f32::INFINITY), 1.0);
        assert_eq!(db_to_gain(f32::NEG_INFINITY), 0.0);
        assert_eq!(db_to_gain(f32::NAN), 0.0);
    }

    #[test]
    fn unity_and_half_amplitude_are_the_familiar_db_values() {
        assert_eq!(gain_to_db(1.0), Some(0.0));
        let half = gain_to_db(0.5).expect("0.5 is audible");
        assert!((half - -6.0206).abs() < 1e-3, "half amplitude is {half} dB");
    }

    #[test]
    fn a_nudge_stays_inside_the_slider() {
        assert!((nudge_position(0.5, STEP) - 0.52).abs() < 1e-6);
        assert!((nudge_position(0.5, -STEP_LARGE) - 0.45).abs() < 1e-6);
        assert_eq!(nudge_position(1.0, STEP), 1.0);
        assert_eq!(nudge_position(0.01, -STEP), 0.0);
        assert_eq!(nudge_position(0.5, f32::NAN), 0.5);
    }

    #[test]
    fn the_default_position_is_eighteen_db_below_unity() {
        let db = position_to_db(DEFAULT_POSITION).expect("the default is audible");
        assert!((db - -18.0).abs() < 1e-4, "the default is {db} dB");
    }
}
