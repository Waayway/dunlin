use app_core::{EqualizerSettings, PREAMP_MAX_DB, PREAMP_MIN_DB, peak_boost_db};
use gpui::{AnyElement, Context, IntoElement, Styled, div, prelude::*};

use crate::app::AppShell;
use crate::pages::settings::{button, radio_row};
use crate::theme::Theme;
use crate::theme::type_scale::TypeScaleExt;

const PREAMP_STEP_DB: f32 = 1.0;

/// The preamp hint text, and whether it is a clip warning (`true`, shown in
/// `theme.danger`) rather than routine info (`false`, `theme.text_muted`). Only once
/// `peak` is positive does the hint mention the boost at all; what it says past that
/// depends on `auto_headroom`: on, the bands' own headroom already keeps them clear of
/// full scale and it is the pre-amp stacked on top that can still clip, so the warning
/// stays as it always was; off, nothing pre-emptive is protecting the bands either, but
/// the equalizer stage's limiter catches whatever gets through, so the hint says that
/// instead of telling the owner to turn the pre-amp down — reassurance, not a warning.
fn preamp_hint(peak: f64, preamp_db: f32, auto_headroom: bool) -> (String, bool) {
    if peak <= 0.0 {
        return (
            "Applied before the bands. Pull it down to make room for a boost, or up if \
             the whole curve plays back too quiet."
                .to_string(),
            false,
        );
    }
    let loudest = peak as f32 + preamp_db;
    let tail = if auto_headroom {
        "May clip: lower the preamp."
    } else {
        "Peaks above full scale will be limited."
    };
    (
        format!(
            "The bands boost by up to {peak:.1} dB; with this pre-amp the loudest point \
             reaches {loudest:+.1} dB. {tail}"
        ),
        auto_headroom,
    )
}

impl AppShell {
    /// The pre-amp: a −/value/+ row like the other exact-number fields, the bands'
    /// own peak boost underneath it, and — only once that boost is positive — a hint
    /// about what happens at the top of that boost (see [`preamp_hint`]).
    pub(super) fn eq_preamp_row(
        &mut self,
        theme: &Theme,
        equalizer: &EqualizerSettings,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let preamp_db = equalizer.preamp_db;
        let peak = peak_boost_db(&equalizer.points());
        let (hint, is_warning) = preamp_hint(peak, preamp_db, equalizer.auto_headroom);
        let control = div()
            .flex()
            .flex_row()
            .items_center()
            .flex_wrap()
            .gap(theme.gap_small)
            .child(radio_row(
                theme,
                "eq-preamp-down",
                "−",
                false,
                cx.listener(move |shell, _event, _window, cx| {
                    shell.set_eq_preamp_db(preamp_db - PREAMP_STEP_DB, cx);
                }),
            ))
            .child(
                div()
                    .flex_none()
                    .w(theme.eq_field_value_width)
                    .text_center()
                    .numeric()
                    .text_color(theme.text)
                    // One decimal (D-35: matches the eq graph's own gain fields,
                    // `point_panel.rs`'s `{gain_db:+.1}`) — `auto_eq_preamp` can land on
                    // a fractional value, which `{:+.0}` used to silently round away.
                    .child(format!("{preamp_db:+.1} dB")),
            )
            .child(radio_row(
                theme,
                "eq-preamp-up",
                "+",
                false,
                cx.listener(move |shell, _event, _window, cx| {
                    shell.set_eq_preamp_db(preamp_db + PREAMP_STEP_DB, cx);
                }),
            ));
        let control = if peak > 0.0 {
            control.child(button(
                theme,
                "eq-preamp-auto",
                "Auto pre-amp",
                cx.listener(|shell, _event, _window, cx| {
                    shell.auto_eq_preamp(cx);
                }),
            ))
        } else {
            control
        };
        // Built by hand rather than through `setting_row`: that helper's hint is always
        // `text_muted`, and the clip warning has to stand out in `theme.danger`.
        let hint_color = if is_warning {
            theme.danger
        } else {
            theme.text_muted
        };
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap(theme.gap_small)
            .py(theme.gap_small)
            .child(div().text_color(theme.text).child("Pre-amp"))
            .child(div().text_color(hint_color).child(format!(
                "{hint} Range {PREAMP_MIN_DB:.0} to {PREAMP_MAX_DB:+.0} dB."
            )))
            .child(control)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flat_curve_gets_the_routine_hint_regardless_of_auto_headroom() {
        let (hint, is_warning) = preamp_hint(0.0, 3.0, true);
        assert!(hint.starts_with("Applied before the bands."));
        assert!(!is_warning);
        let (hint_off, is_warning_off) = preamp_hint(0.0, 3.0, false);
        assert_eq!(hint, hint_off);
        assert!(!is_warning_off);
    }

    #[test]
    fn auto_headroom_on_warns_to_lower_the_preamp() {
        let (hint, is_warning) = preamp_hint(6.0, 2.0, true);
        assert!(hint.contains("the loudest point reaches +8.0 dB"));
        assert!(hint.ends_with("May clip: lower the preamp."));
        assert!(is_warning);
    }

    #[test]
    fn auto_headroom_off_reassures_about_the_limiter_instead() {
        let (hint, is_warning) = preamp_hint(6.0, 2.0, false);
        assert!(hint.contains("the loudest point reaches +8.0 dB"));
        assert!(hint.ends_with("Peaks above full scale will be limited."));
        assert!(
            !is_warning,
            "the limiter handles it, so this is not a warning"
        );
    }
}
