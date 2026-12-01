use app_core::{BandKind, EqPoint};
use gpui::component::Icon;
use gpui::{AnyElement, Context, IntoElement, SharedString, Styled, div, prelude::*};

use crate::app::AppShell;
use crate::assets::{
    EQ_HIGH_PASS_ICON_PATH, EQ_HIGH_SHELF_ICON_PATH, EQ_LOW_PASS_ICON_PATH, EQ_LOW_SHELF_ICON_PATH,
    EQ_PEAK_ICON_PATH,
};
use crate::components::icon::icon;
use crate::components::tooltip::simple_tooltip;
use crate::equalizer_action::{step_frequency_hz, step_gain_db, step_q};
use crate::pages::settings::{button, radio_row, setting_row, toggle_row};
use crate::theme::Theme;

impl AppShell {
    /// The selected point's detail panel: its type, exact frequency/gain/Q, whether it
    /// is enabled, and a way to remove it — the exact-numbers complement to dragging it
    /// on the graph above.
    pub(super) fn eq_point_panel(
        &mut self,
        theme: &Theme,
        index: usize,
        point: EqPoint,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        div()
            .flex()
            .flex_col()
            .gap(theme.gap_small)
            .p(theme.gap)
            .rounded(theme.radius_small)
            .bg(theme.surface_hover)
            .child(self.eq_type_row(theme, index, point, cx))
            .child(self.eq_frequency_row(theme, index, point, cx))
            .child(self.eq_gain_row(theme, index, point, cx))
            .child(self.eq_q_row(theme, index, point, cx))
            .child(setting_row(
                theme,
                "Enabled",
                None,
                toggle_row(
                    theme,
                    format!("eq-point-{index}-enabled"),
                    point.enabled,
                    cx.listener(move |shell, _event, _window, cx| {
                        let next = EqPoint {
                            enabled: !point.enabled,
                            ..point
                        };
                        shell.update_eq_point(index, next, cx);
                    }),
                ),
            ))
            .child(button(
                theme,
                format!("eq-point-{index}-remove"),
                "Remove",
                cx.listener(move |shell, _event, _window, cx| {
                    shell.remove_eq_point(index, cx);
                }),
            ))
    }

    fn eq_type_row(
        &mut self,
        theme: &Theme,
        index: usize,
        point: EqPoint,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let buttons: Vec<_> = BandKind::ALL
            .into_iter()
            .map(|kind| {
                eq_kind_button(
                    theme,
                    format!("eq-point-{index}-kind-{kind:?}"),
                    kind,
                    point.kind == kind,
                    cx.listener(move |shell, _event, _window, cx| {
                        shell.update_eq_point(index, switch_kind(point, kind), cx);
                    }),
                )
            })
            .collect();
        setting_row(
            theme,
            "Type",
            None,
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap(theme.gap_small)
                .children(buttons)
                .into_any_element(),
        )
    }

    fn eq_frequency_row(
        &mut self,
        theme: &Theme,
        index: usize,
        point: EqPoint,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        eq_stepper_row(
            theme,
            format!("eq-point-{index}-frequency"),
            "Frequency",
            frequency_label(point.frequency_hz),
            cx.listener(move |shell, _event, _window, cx| {
                let next = EqPoint {
                    frequency_hz: step_frequency_hz(point.frequency_hz, false, false),
                    ..point
                };
                shell.update_eq_point(index, next, cx);
            }),
            cx.listener(move |shell, _event, _window, cx| {
                let next = EqPoint {
                    frequency_hz: step_frequency_hz(point.frequency_hz, true, false),
                    ..point
                };
                shell.update_eq_point(index, next, cx);
            }),
        )
    }

    fn eq_gain_row(
        &mut self,
        theme: &Theme,
        index: usize,
        point: EqPoint,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let label = if point.kind.uses_gain() {
            "Gain".to_string()
        } else {
            format!("Gain (ignored by {})", point.kind.label())
        };
        eq_stepper_row(
            theme,
            format!("eq-point-{index}-gain"),
            label,
            format!("{:+.1} dB", point.gain_db),
            cx.listener(move |shell, _event, _window, cx| {
                let next = EqPoint {
                    gain_db: step_gain_db(point.gain_db, false, false),
                    ..point
                };
                shell.update_eq_point(index, next, cx);
            }),
            cx.listener(move |shell, _event, _window, cx| {
                let next = EqPoint {
                    gain_db: step_gain_db(point.gain_db, true, false),
                    ..point
                };
                shell.update_eq_point(index, next, cx);
            }),
        )
    }

    fn eq_q_row(
        &mut self,
        theme: &Theme,
        index: usize,
        point: EqPoint,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        eq_stepper_row(
            theme,
            format!("eq-point-{index}-q"),
            "Q",
            format!("{:.2}", point.q),
            cx.listener(move |shell, _event, _window, cx| {
                let next = EqPoint {
                    q: step_q(point.q, false, false),
                    ..point
                };
                shell.update_eq_point(index, next, cx);
            }),
            cx.listener(move |shell, _event, _window, cx| {
                let next = EqPoint {
                    q: step_q(point.q, true, false),
                    ..point
                };
                shell.update_eq_point(index, next, cx);
            }),
        )
    }
}

/// The default Q a brand-new peak/shelf point gets — switching *to* a low/high-pass
/// only resets Q away from this (see [`switch_kind`]) when it is still sitting there,
/// never overriding a Q the owner dialled in by hand.
const PEAKING_DEFAULT_Q: f32 = 1.41;
/// The flat (Butterworth) low/high-pass Q — no resonance bump before the rolloff.
const CUTOFF_DEFAULT_Q: f32 = 0.707;

/// `point` with its kind switched to `kind`: a low-pass/high-pass has no gain, so the
/// stored field is zeroed rather than left showing a stale number nobody can edit
/// (`BandKind::uses_gain`), and its Q resets to the flat Butterworth default *only* if
/// it was still sitting at the peaking default — a Q the owner already changed by hand
/// survives the switch.
fn switch_kind(point: EqPoint, kind: BandKind) -> EqPoint {
    let mut next = EqPoint { kind, ..point };
    if !kind.uses_gain() {
        next.gain_db = 0.0;
        if (point.q - PEAKING_DEFAULT_Q).abs() < 1e-3 {
            next.q = CUTOFF_DEFAULT_Q;
        }
    }
    next
}

/// Which glyph a kind's type button draws — original artwork registered in
/// `assets.rs`, not part of gpui-kit's Lucide bundle.
fn icon_path_for_kind(kind: BandKind) -> &'static str {
    match kind {
        BandKind::Peak => EQ_PEAK_ICON_PATH,
        BandKind::LowShelf => EQ_LOW_SHELF_ICON_PATH,
        BandKind::HighShelf => EQ_HIGH_SHELF_ICON_PATH,
        BandKind::LowPass => EQ_LOW_PASS_ICON_PATH,
        BandKind::HighPass => EQ_HIGH_PASS_ICON_PATH,
    }
}

/// One of the Type row's five buttons: a filter-response glyph, no text, selected one
/// filled with the accent colour — `radio_row`'s look, minus the label, plus a tooltip
/// naming the kind since the glyph alone is this small.
fn eq_kind_button(
    theme: &Theme,
    id: impl Into<SharedString>,
    kind: BandKind,
    selected: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> AnyElement {
    div()
        .id(id.into())
        .flex()
        .items_center()
        .justify_center()
        .size(theme.icon_button_size)
        .rounded(theme.radius_small)
        .cursor_pointer()
        .border_1()
        .border_color(if selected { theme.accent } else { theme.border })
        .bg(if selected {
            theme.accent
        } else {
            theme.surface
        })
        .when(!selected, |row| {
            row.hover(|row| row.bg(theme.surface_hover))
        })
        .on_click(on_click)
        .child(icon(
            Icon::default().path(icon_path_for_kind(kind)),
            theme.icon_size,
            if selected {
                theme.accent_text
            } else {
                theme.text
            },
        ))
        .tooltip(simple_tooltip(kind.label()))
        .into_any_element()
}

/// A label, a −/value/+ triple — the shape every exact-number field on this panel has.
fn eq_stepper_row(
    theme: &Theme,
    id_prefix: impl Into<gpui::SharedString>,
    label: impl Into<gpui::SharedString>,
    value: impl Into<gpui::SharedString>,
    on_down: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
    on_up: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> AnyElement {
    let id_prefix = id_prefix.into();
    setting_row(
        theme,
        label,
        None,
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme.gap_small)
            .child(radio_row(
                theme,
                format!("{id_prefix}-down"),
                "−",
                false,
                on_down,
            ))
            .child(
                div()
                    .flex_none()
                    .w(theme.eq_field_value_width)
                    .text_center()
                    .text_color(theme.text)
                    .child(value.into()),
            )
            .child(radio_row(
                theme,
                format!("{id_prefix}-up"),
                "+",
                false,
                on_up,
            ))
            .into_any_element(),
    )
}

/// "63 Hz", "31.5 Hz", "1.2 kHz" — the same kind of readout `app_core::eq_band_label`
/// gave the fixed ten centres, generalised to any frequency a point can sit at: a whole
/// number where the value has no meaningful fraction, one decimal place otherwise.
fn frequency_label(hz: f32) -> String {
    if hz >= 1_000.0 {
        format!("{:.2} kHz", hz / 1_000.0)
    } else if (hz.round() - hz).abs() < 0.05 {
        format!("{hz:.0} Hz")
    } else {
        format!("{hz:.1} Hz")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_hertz_values_show_no_decimal() {
        assert_eq!(frequency_label(63.0), "63 Hz");
        assert_eq!(frequency_label(20.0), "20 Hz");
    }

    #[test]
    fn fractional_hertz_values_show_one_decimal() {
        assert_eq!(frequency_label(31.5), "31.5 Hz");
    }

    #[test]
    fn kilohertz_values_show_two_decimals() {
        assert_eq!(frequency_label(1_000.0), "1.00 kHz");
        assert_eq!(frequency_label(16_000.0), "16.00 kHz");
    }

    #[test]
    fn switching_a_default_peak_to_low_pass_flattens_its_q_and_zeroes_its_gain() {
        let peak = EqPoint::new(BandKind::Peak, 1_000.0, 6.0, PEAKING_DEFAULT_Q, true);
        let switched = switch_kind(peak, BandKind::LowPass);
        assert_eq!(switched.kind, BandKind::LowPass);
        assert_eq!(switched.q, CUTOFF_DEFAULT_Q);
        assert_eq!(switched.gain_db, 0.0);
    }

    #[test]
    fn switching_a_hand_tuned_q_to_low_pass_leaves_the_q_alone() {
        let peak = EqPoint::new(BandKind::Peak, 1_000.0, 6.0, 4.0, true);
        let switched = switch_kind(peak, BandKind::HighPass);
        assert_eq!(switched.q, 4.0);
    }

    #[test]
    fn switching_between_gain_kinds_keeps_the_gain_and_q() {
        let shelf = EqPoint::new(BandKind::LowShelf, 200.0, 6.0, 1.0, true);
        let switched = switch_kind(shelf, BandKind::Peak);
        assert_eq!(switched.gain_db, 6.0);
        assert_eq!(switched.q, 1.0);
    }
}
