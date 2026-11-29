use crate::volume::position_to_db;

/// What a position reads as next to the slider, always visible: `Mute` at silence,
/// otherwise the dB value rounded to a whole number (`-18 dB`, `0 dB`).
///
/// Rounding is away from zero only in magnitude, never in sign: -0.4 dB rounds to
/// `0 dB`, never `-0 dB`. Whole numbers because the readout sits in a fixed-width
/// column in the player bar and a decimal would make it the widest thing there for the
/// sake of a difference no one can hear.
pub fn volume_label(position: f32) -> String {
    match position_to_db(position) {
        None => "Mute".to_string(),
        Some(db) => {
            let rounded = db.round();
            // `-0.0_f32 as i32` is 0, but formatting the float itself would print "-0".
            format!("{} dB", rounded as i32)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::volume::{DEFAULT_POSITION, FLOOR_DB, gain_to_position};

    #[test]
    fn silence_reads_as_mute_and_unity_as_zero_db() {
        assert_eq!(volume_label(0.0), "Mute");
        assert_eq!(volume_label(-1.0), "Mute");
        assert_eq!(volume_label(f32::NAN), "Mute");
        assert_eq!(volume_label(1.0), "0 dB");
    }

    #[test]
    fn the_readout_is_whole_decibels_and_never_minus_zero() {
        assert_eq!(volume_label(DEFAULT_POSITION), "-18 dB");
        assert_eq!(volume_label(0.5), "-30 dB");
        assert_eq!(volume_label(0.25), "-45 dB");
        assert_eq!(volume_label(0.01), "-59 dB");
        // -0.3 dB: close enough to unity to round there, and it must not print "-0 dB".
        assert_eq!(volume_label(0.995), "0 dB");
    }

    #[test]
    fn the_floor_is_sixty_db_below_unity() {
        assert_eq!(volume_label(f32::MIN_POSITIVE), format!("{FLOOR_DB:.0} dB"));
    }

    #[test]
    fn a_gain_from_the_player_reads_back_as_the_same_label() {
        // What the player bar actually does: `PlayerState::volume` is a linear gain.
        assert_eq!(volume_label(gain_to_position(1.0)), "0 dB");
        assert_eq!(volume_label(gain_to_position(0.0)), "Mute");
        assert_eq!(volume_label(gain_to_position(0.5)), "-6 dB");
    }
}
