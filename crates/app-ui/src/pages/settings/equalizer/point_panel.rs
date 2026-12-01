use app_core::{BandKind, EqPoint};
use gpui::{AnyElement, Context, IntoElement, Styled, div, prelude::*};

use crate::app::AppShell;
use crate::equalizer_action::{step_frequency_hz, step_gain_db, step_q};
use crate::pages::settings::{button, radio_group, radio_row, setting_row, toggle_row};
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
        let kinds: Vec<_> = BandKind::ALL
            .into_iter()
            .map(|kind| {
                radio_row(
                    theme,
                    format!("eq-point-{index}-kind-{kind:?}"),
                    kind.label(),
                    point.kind == kind,
                    cx.listener(move |shell, _event, _window, cx| {
                        let next = EqPoint { kind, ..point };
                        shell.update_eq_point(index, next, cx);
                    }),
                )
            })
            .collect();
        setting_row(theme, "Type", None, radio_group(theme, kinds))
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
}
