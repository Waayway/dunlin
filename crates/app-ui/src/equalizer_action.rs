use app_core::{EqEditTarget, EqPoint, EqPreset, EqualizerSettings, OutputKey, auto_preamp_db};
use gpui::{Context, Window};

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
    /// The equalizer settings in force for whichever profile is being edited — read
    /// fresh from the hub rather than cached, the same way every other settings-page
    /// control reads its own slice.
    pub(crate) fn eq_settings(&self) -> EqualizerSettings {
        let settings = self.settings.current();
        settings
            .target_equalizer(&self.eq_editor.edit_target)
            .clone()
    }

    pub(crate) fn select_eq_point(&mut self, index: usize, cx: &mut Context<Self>) {
        self.eq_editor.selected = index;
        cx.notify();
    }

    /// Switches which profile the graph and the rest of the controls edit.
    pub(crate) fn set_eq_edit_target(&mut self, target: EqEditTarget, cx: &mut Context<Self>) {
        self.eq_editor.edit_target = target;
        self.eq_editor.selected = 0;
        cx.notify();
    }

    /// "Use a separate EQ for \<output\>": creates that output's own profile (a copy of
    /// whatever is effective for it right now) and switches the edit target to it.
    /// Does nothing if the current output is not known.
    pub(crate) fn use_separate_eq_for_current_output(&mut self, cx: &mut Context<Self>) {
        let Some(info) = self.latest_player_state.current_output.clone() else {
            return;
        };
        let key = info.key.clone();
        self.edit_settings(|settings| settings.create_output_profile(&info), cx);
        self.set_eq_edit_target(EqEditTarget::Output(key), cx);
    }

    /// "Use the default EQ for \<output\>": removes that output's own profile outright
    /// (no confirmation — the same one-click removal the block lists and the keyboard
    /// page's overrides already use). Falls back to editing Default if the profile
    /// removed was the one on screen.
    pub(crate) fn use_default_eq_for_output(&mut self, key: OutputKey, cx: &mut Context<Self>) {
        let editing_it = self.eq_editor.edit_target == EqEditTarget::Output(key.clone());
        self.edit_settings(|settings| settings.remove_output_profile(&key), cx);
        if editing_it {
            self.set_eq_edit_target(EqEditTarget::Default, cx);
        }
    }

    /// Replaces point `index` of the edit target's custom curve (switching to Custom if
    /// a named preset was showing) and keeps it selected.
    pub(crate) fn update_eq_point(&mut self, index: usize, point: EqPoint, cx: &mut Context<Self>) {
        self.edit_eq_target(cx, |equalizer| equalizer.with_point_updated(index, point));
        self.eq_editor.selected = index;
        cx.notify();
    }

    /// Adds `point` to the edit target's custom curve and selects it.
    pub(crate) fn add_eq_point(&mut self, point: EqPoint, cx: &mut Context<Self>) {
        let before = self.eq_settings().points().points.len();
        self.edit_eq_target(cx, |equalizer| equalizer.with_point_added(point));
        let after = self.eq_settings().points().points.len();
        if after > before {
            self.eq_editor.selected = after - 1;
        }
        cx.notify();
    }

    /// Removes point `index` from the edit target's custom curve. Does nothing if it is
    /// the last point left — [`app_core::ParametricEq::with_point_removed`]'s own floor.
    pub(crate) fn remove_eq_point(&mut self, index: usize, cx: &mut Context<Self>) {
        self.edit_eq_target(cx, |equalizer| equalizer.with_point_removed(index));
        let count = self.eq_settings().points().points.len();
        self.eq_editor.clamp_selection(count);
        cx.notify();
    }

    pub(crate) fn set_eq_preset(&mut self, preset: EqPreset, cx: &mut Context<Self>) {
        self.edit_eq_target(cx, |equalizer| equalizer.with_preset(preset));
    }

    pub(crate) fn set_eq_preamp_db(&mut self, preamp_db: f32, cx: &mut Context<Self>) {
        self.edit_eq_target(cx, |equalizer| equalizer.with_preamp_db(preamp_db));
    }

    pub(crate) fn set_eq_auto_headroom(&mut self, auto_headroom: bool, cx: &mut Context<Self>) {
        self.edit_eq_target(cx, |equalizer| equalizer.with_auto_headroom(auto_headroom));
    }

    /// The one-click fix for the clip warning: pulls the pre-amp down by exactly the
    /// bands' own peak boost.
    pub(crate) fn auto_eq_preamp(&mut self, cx: &mut Context<Self>) {
        let preamp = auto_preamp_db(&self.eq_settings().points());
        self.set_eq_preamp_db(preamp, cx);
    }

    /// The Equalizer section's "Reset": back to Flat with an empty custom curve and no
    /// pre-amp, distinct from clicking the Flat preset pill (which keeps the drawn
    /// curve underneath for an A/B comparison). Resets whichever profile is the edit
    /// target, not necessarily Default.
    ///
    /// D-31: a hand-drawn curve used to be one click from gone, with no way back. The
    /// curve this was about to throw away is kept right here, in the Undo action's own
    /// closure, rather than re-derived later — so Undo restores exactly what was there,
    /// even if the editor has since moved on to a different output's profile. Resetting
    /// an already-flat equalizer has nothing to lose, so it skips the toast.
    pub(crate) fn reset_equalizer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let target = self.eq_editor.edit_target.clone();
        let previous = self.eq_settings();
        self.edit_eq_target(cx, |_| EqualizerSettings::flat());
        self.eq_editor.selected = 0;
        cx.notify();
        if previous.is_flat() {
            return;
        }
        self.show_undo_toast(window, cx, "Equalizer reset", move |shell, cx| {
            shell.edit_target_equalizer(&target, cx, |_| previous.clone());
        });
    }

    /// Reads the edit target's current curve, lets `f` compute the next one, and writes
    /// it back to whichever profile the target names — `Settings::equalizer` for
    /// `EqEditTarget::Default`, or that output's own profile for `EqEditTarget::Output`.
    /// The shared plumbing every mutator above goes through, so none of them has to know
    /// which of the two that is.
    fn edit_eq_target(
        &mut self,
        cx: &mut Context<Self>,
        f: impl FnOnce(EqualizerSettings) -> EqualizerSettings,
    ) {
        let target = self.eq_editor.edit_target.clone();
        self.edit_target_equalizer(&target, cx, f);
    }

    /// [`Self::edit_eq_target`] for a target named explicitly rather than read off
    /// `self.eq_editor.edit_target` — what `reset_equalizer`'s Undo action needs: by
    /// the time it runs, the editor may already be showing a different profile.
    fn edit_target_equalizer(
        &mut self,
        target: &EqEditTarget,
        cx: &mut Context<Self>,
        f: impl FnOnce(EqualizerSettings) -> EqualizerSettings,
    ) {
        let target = target.clone();
        self.edit_equalizer(
            move |settings| {
                let next = f(settings.target_equalizer(&target).clone());
                settings.set_target_equalizer(&target, next);
            },
            cx,
        );
    }
}

#[cfg(test)]
mod tests {
    use app_core::{BandKind, ParametricEq};
    use app_settings::Settings;

    use super::*;

    /// D-31's reducer test, at the `Settings` layer `reset_equalizer` and its Undo
    /// action both write through (`target_equalizer`/`set_target_equalizer`): a
    /// hand-drawn curve survives a reset-then-undo round trip bit for bit, the same
    /// guarantee `reset_equalizer` gives by capturing the previous value itself rather
    /// than trying to reconstruct it later.
    #[test]
    fn resetting_the_equalizer_then_undoing_restores_the_drawn_curve() {
        let mut settings = Settings::default();
        let drawn = EqualizerSettings {
            preset: EqPreset::Custom,
            custom: ParametricEq::new([EqPoint::new(BandKind::Peak, 1_000.0, 4.0, 1.0, true)]),
            preamp_db: -3.0,
            auto_headroom: false,
        };
        settings.set_target_equalizer(&EqEditTarget::Default, drawn.clone());
        assert!(!drawn.is_flat(), "the fixture needs something to lose");

        // Reset: exactly what `reset_equalizer` does — capture, then overwrite.
        let previous = settings.target_equalizer(&EqEditTarget::Default).clone();
        settings.set_target_equalizer(&EqEditTarget::Default, EqualizerSettings::flat());
        assert!(settings.target_equalizer(&EqEditTarget::Default).is_flat());

        // Undo: what the toast's action runs.
        settings.set_target_equalizer(&EqEditTarget::Default, previous);
        assert_eq!(settings.target_equalizer(&EqEditTarget::Default), &drawn);
    }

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
