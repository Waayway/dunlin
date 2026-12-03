use app_core::{BandKind, EqPoint};
use gpui::{AnyElement, Context, IntoElement, SharedString, Styled, div, prelude::*};

use crate::app::AppShell;
use crate::equalizer_action::{step_frequency_hz, step_gain_db, step_q};
use crate::pages::settings::{button, setting_row, toggle_row};
use crate::theme::Theme;
use crate::theme::type_scale::TypeScaleExt;

use super::axis;
use super::field_slider::eq_slider_field;
use super::kind_button::{eq_kind_button, switch_kind};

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
            .child(
                // Frequency, gain and Q side by side: they are edited together (move the
                // point, then shape it), so a drag from one slider to the next should be
                // short. Wraps under each other when the window is too narrow for three.
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap_x(theme.gap)
                    .child(self.eq_frequency_row(theme, index, point, cx))
                    .child(self.eq_gain_row(theme, index, point, cx))
                    .child(self.eq_q_row(theme, index, point, cx)),
            )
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

    /// Frequency: a logarithmic slider (`axis::hz_to_fraction` is the same mapping the
    /// graph's own x-axis uses, so the slider and a point's x position on the graph
    /// always agree) plus the exact value beside it.
    fn eq_frequency_row(
        &mut self,
        theme: &Theme,
        index: usize,
        point: EqPoint,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let focus = self.eq_frequency_focus.clone();
        let slider = eq_slider_field(
            theme,
            cx,
            format!("eq-point-{index}-frequency-slider"),
            &focus,
            index,
            point,
            point.frequency_hz,
            false,
            axis::hz_to_fraction,
            axis::fraction_to_hz,
            |point, hz| EqPoint {
                frequency_hz: hz,
                ..point
            },
            step_frequency_hz,
        );
        eq_field_row(
            theme,
            "Frequency",
            frequency_label(point.frequency_hz),
            slider,
        )
    }

    /// Gain: ±15 dB, linear, with a detent at 0 (`axis::fraction_to_gain_slider`).
    /// Meaningless for a low-pass/high-pass (`BandKind::uses_gain`), so for those the
    /// slider is disabled and the value reads 0 dB rather than whatever this point's
    /// `gain_db` field happens to still hold.
    fn eq_gain_row(
        &mut self,
        theme: &Theme,
        index: usize,
        point: EqPoint,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let usable = point.kind.uses_gain();
        let gain_db = if usable { point.gain_db } else { 0.0 };
        let focus = self.eq_gain_focus.clone();
        let slider = eq_slider_field(
            theme,
            cx,
            format!("eq-point-{index}-gain-slider"),
            &focus,
            index,
            point,
            gain_db,
            !usable,
            axis::gain_to_slider_fraction,
            axis::fraction_to_gain_slider,
            |point, gain_db| EqPoint { gain_db, ..point },
            step_gain_db,
        );
        let label = if usable {
            "Gain".to_string()
        } else {
            format!("Gain (ignored by {})", point.kind.label())
        };
        eq_field_row(theme, label, format!("{gain_db:+.1} dB"), slider)
    }

    /// Q: logarithmic like frequency, 0.1 to 10.
    fn eq_q_row(
        &mut self,
        theme: &Theme,
        index: usize,
        point: EqPoint,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let focus = self.eq_q_focus.clone();
        let slider = eq_slider_field(
            theme,
            cx,
            format!("eq-point-{index}-q-slider"),
            &focus,
            index,
            point,
            point.q,
            false,
            axis::q_to_fraction,
            axis::fraction_to_q,
            |point, q| EqPoint { q, ..point },
            step_q,
        );
        eq_field_row(theme, "Q", format!("{:.2}", point.q), slider)
    }
}

/// A label, the slider itself, and the exact value beside it — the shape every
/// frequency/gain/Q field on this panel has.
fn eq_field_row(
    theme: &Theme,
    label: impl Into<SharedString>,
    value: impl Into<SharedString>,
    slider: impl IntoElement,
) -> AnyElement {
    setting_row(
        theme,
        label,
        None,
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme.gap_small)
            .child(slider)
            .child(
                div()
                    .flex_none()
                    .w(theme.eq_field_value_width)
                    .numeric()
                    .text_color(theme.text)
                    .child(value.into()),
            )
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
