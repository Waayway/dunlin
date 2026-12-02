use app_core::{EqPoint, EqPreset, EqualizerSettings, auto_preamp_db};
use gpui::Context;

use crate::app::AppShell;

/// One semitone (2^(1/12)): the keyboard/stepper step for a point's frequency. Musical
/// rather than a round number of Hz, since the axis itself is logarithmic — a flat 10 Hz
/// step would be a huge jump at the bottom of the graph and invisible at the top.
pub(crate) const SEMITONE_RATIO: f32 = 1.059_463_1;
/// The Shift-held frequency step: half an octave, for crossing the graph quickly.
pub(crate) const HALF_OCTAVE_RATIO: f32 = std::f32::consts::SQRT_2;

pub(crate) const GAIN_STEP_DB: f32 = 0.5;
pub(crate) const GAIN_STEP_DB_BIG: f32 = 2.0;

pub(crate) const Q_STEP_RATIO: f32 = 1.1;
pub(crate) const Q_STEP_RATIO_BIG: f32 = 1.5;

/// One keyboard/stepper step of `hz`, clamped to the axis range.
pub(crate) fn step_frequency_hz(hz: f32, up: bool, big: bool) -> f32 {
    let ratio = if big {
        HALF_OCTAVE_RATIO
    } else {
        SEMITONE_RATIO
    };
    let next = if up { hz * ratio } else { hz / ratio };
    next.clamp(EqPoint::MIN_FREQUENCY_HZ, EqPoint::MAX_FREQUENCY_HZ)
}

/// One keyboard/stepper step of `gain_db`, clamped to the axis range.
pub(crate) fn step_gain_db(gain_db: f32, up: bool, big: bool) -> f32 {
    let step = if big { GAIN_STEP_DB_BIG } else { GAIN_STEP_DB };
    let next = if up { gain_db + step } else { gain_db - step };
    next.clamp(EqPoint::MIN_GAIN_DB, EqPoint::MAX_GAIN_DB)
}

/// One wheel notch/stepper step of `q`, clamped to its range. Multiplicative, like the
/// frequency step: `q` spans a 100x range (0.1 to 10), where a flat step would be far
/// too coarse at the bottom and far too fine at the top.
pub(crate) fn step_q(q: f32, up: bool, big: bool) -> f32 {
    let ratio = if big { Q_STEP_RATIO_BIG } else { Q_STEP_RATIO };
    let next = if up { q * ratio } else { q / ratio };
    next.clamp(EqPoint::MIN_Q, EqPoint::MAX_Q)
}

impl AppShell {
    /// The equalizer settings in force right now — read fresh from the hub rather than
    /// cached, the same way every other settings-page control reads its own slice.
    pub(crate) fn eq_settings(&self) -> EqualizerSettings {
        self.settings.current().equalizer
    }

    pub(crate) fn select_eq_point(&mut self, index: usize, cx: &mut Context<Self>) {
        self.eq_editor.selected = index;
        cx.notify();
    }

    /// Replaces point `index` of the custom curve (switching to Custom if a named
    /// preset was showing) and keeps it selected.
    pub(crate) fn update_eq_point(&mut self, index: usize, point: EqPoint, cx: &mut Context<Self>) {
        self.edit_equalizer(
            |settings| {
                settings.equalizer =
                    std::mem::take(&mut settings.equalizer).with_point_updated(index, point);
            },
            cx,
        );
        self.eq_editor.selected = index;
        cx.notify();
    }

    /// Adds `point` to the custom curve and selects it.
    pub(crate) fn add_eq_point(&mut self, point: EqPoint, cx: &mut Context<Self>) {
        let before = self.eq_settings().points().points.len();
        self.edit_equalizer(
            |settings| {
                settings.equalizer =
                    std::mem::take(&mut settings.equalizer).with_point_added(point);
            },
            cx,
        );
        let after = self.eq_settings().points().points.len();
        if after > before {
            self.eq_editor.selected = after - 1;
        }
        cx.notify();
    }

    /// Removes point `index` from the custom curve. Does nothing if it is the last
    /// point left — [`app_core::ParametricEq::with_point_removed`]'s own floor.
    pub(crate) fn remove_eq_point(&mut self, index: usize, cx: &mut Context<Self>) {
        self.edit_equalizer(
            |settings| {
                settings.equalizer =
                    std::mem::take(&mut settings.equalizer).with_point_removed(index);
            },
            cx,
        );
        let count = self.eq_settings().points().points.len();
        self.eq_editor.clamp_selection(count);
        cx.notify();
    }

    pub(crate) fn set_eq_preset(&mut self, preset: EqPreset, cx: &mut Context<Self>) {
        self.edit_equalizer(
            |settings| settings.equalizer = settings.equalizer.clone().with_preset(preset),
            cx,
        );
    }

    pub(crate) fn set_eq_preamp_db(&mut self, preamp_db: f32, cx: &mut Context<Self>) {
        self.edit_equalizer(
            |settings| settings.equalizer = settings.equalizer.clone().with_preamp_db(preamp_db),
            cx,
        );
    }

    pub(crate) fn set_eq_auto_headroom(&mut self, auto_headroom: bool, cx: &mut Context<Self>) {
        self.edit_equalizer(
            |settings| {
                settings.equalizer = settings.equalizer.clone().with_auto_headroom(auto_headroom)
            },
            cx,
        );
    }

    /// The one-click fix for the clip warning: pulls the pre-amp down by exactly the
    /// bands' own peak boost.
    pub(crate) fn auto_eq_preamp(&mut self, cx: &mut Context<Self>) {
        let preamp = auto_preamp_db(&self.eq_settings().points());
        self.set_eq_preamp_db(preamp, cx);
    }

    /// The Equalizer section's "Reset": back to Flat with an empty custom curve and no
    /// pre-amp, distinct from clicking the Flat preset pill (which keeps the drawn
    /// curve underneath for an A/B comparison).
    pub(crate) fn reset_equalizer(&mut self, cx: &mut Context<Self>) {
        self.edit_equalizer(
            |settings| settings.equalizer = EqualizerSettings::flat(),
            cx,
        );
        self.eq_editor.selected = 0;
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frequency_steps_move_a_semitone_or_half_an_octave_and_clamp() {
        let up = step_frequency_hz(1_000.0, true, false);
        assert!((up / 1_000.0 - SEMITONE_RATIO).abs() < 1e-4);
        let down = step_frequency_hz(1_000.0, false, false);
        assert!((1_000.0 / down - SEMITONE_RATIO).abs() < 1e-4);
        assert_eq!(
            step_frequency_hz(EqPoint::MAX_FREQUENCY_HZ, true, true),
            EqPoint::MAX_FREQUENCY_HZ
        );
        assert_eq!(
            step_frequency_hz(EqPoint::MIN_FREQUENCY_HZ, false, true),
            EqPoint::MIN_FREQUENCY_HZ
        );
    }

    #[test]
    fn gain_steps_are_half_a_db_or_two_and_clamp() {
        assert_eq!(step_gain_db(0.0, true, false), 0.5);
        assert_eq!(step_gain_db(0.0, true, true), 2.0);
        assert_eq!(step_gain_db(0.0, false, false), -0.5);
        assert_eq!(
            step_gain_db(EqPoint::MAX_GAIN_DB, true, true),
            EqPoint::MAX_GAIN_DB
        );
        assert_eq!(
            step_gain_db(EqPoint::MIN_GAIN_DB, false, true),
            EqPoint::MIN_GAIN_DB
        );
    }

    #[test]
    fn q_steps_are_multiplicative_and_clamp() {
        let up = step_q(1.0, true, false);
        assert!((up - Q_STEP_RATIO).abs() < 1e-4);
        assert_eq!(step_q(EqPoint::MAX_Q, true, true), EqPoint::MAX_Q);
        assert_eq!(step_q(EqPoint::MIN_Q, false, true), EqPoint::MIN_Q);
    }
}
