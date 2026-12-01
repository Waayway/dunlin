use app_core::{EqualizerSettings, PREAMP_MAX_DB, PREAMP_MIN_DB, peak_boost_db};
use gpui::{AnyElement, Context, IntoElement, Styled, div, prelude::*};

use crate::app::AppShell;
use crate::pages::settings::{button, radio_row};
use crate::theme::Theme;

const PREAMP_STEP_DB: f32 = 1.0;

impl AppShell {
    /// The pre-amp: a −/value/+ row like the other exact-number fields, the bands'
    /// own peak boost underneath it, and — only once that boost is positive — a clip
    /// warning with a one-click fix.
    pub(super) fn eq_preamp_row(
        &mut self,
        theme: &Theme,
        equalizer: &EqualizerSettings,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let preamp_db = equalizer.preamp_db;
        let peak = peak_boost_db(&equalizer.points());
        let hint = if peak > 0.0 {
            format!(
                "The bands boost by up to {peak:.1} dB; with this pre-amp the loudest point \
                 reaches {:+.1} dB. May clip: lower the preamp.",
                peak as f32 + preamp_db
            )
        } else {
            "Applied before the bands. Pull it down to make room for a boost, or up if \
             the whole curve plays back too quiet."
                .to_string()
        };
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
                    .text_color(theme.text)
                    .child(format!("{preamp_db:+.0} dB")),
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
                "Auto preamp",
                cx.listener(|shell, _event, _window, cx| {
                    shell.auto_eq_preamp(cx);
                }),
            ))
        } else {
            control
        };
        let hint_color = if peak > 0.0 {
            theme.danger
        } else {
            theme.text_muted
        };
        // Built by hand rather than through `setting_row`: that helper's hint is always
        // `text_muted`, and the clip warning has to stand out in `theme.danger`.
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap(theme.gap_small)
            .py(theme.gap_small)
            .child(div().text_color(theme.text).child("Preamp"))
            .child(div().text_color(hint_color).child(format!(
                "{hint} Range {PREAMP_MIN_DB:.0} to {PREAMP_MAX_DB:+.0} dB."
            )))
            .child(control)
            .into_any_element()
    }
}
