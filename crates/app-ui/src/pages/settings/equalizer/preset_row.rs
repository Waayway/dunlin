use app_core::{EqPreset, EqualizerSettings};
use gpui::{AnyElement, Context, IntoElement, Styled, div, prelude::*};

use crate::app::AppShell;
use crate::pages::settings::{button, radio_group, radio_row, setting_row};
use crate::theme::Theme;

impl AppShell {
    /// The seven presets as one radio group, plus "Reset". Clicking Custom plays the
    /// drawn curve; clicking a named one leaves that curve in the file, so Flat is an
    /// A/B switch. Reset goes further than Flat: it throws the drawn curve and the
    /// pre-amp away rather than keeping them underneath.
    pub(super) fn eq_preset_row(
        &mut self,
        theme: &Theme,
        equalizer: &EqualizerSettings,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut presets = Vec::new();
        for preset in EqPreset::ALL {
            presets.push(radio_row(
                theme,
                format!("eq-preset-{preset:?}"),
                preset.label(),
                equalizer.preset == preset,
                cx.listener(move |shell, _event, _window, cx| {
                    shell.set_eq_preset(preset, cx);
                }),
            ));
        }
        setting_row(
            theme,
            "Preset",
            Some(if equalizer.is_flat() {
                "Flat: the equalizer is bypassed and tracks play exactly as mastered.".into()
            } else {
                "Applies to everything that plays, straight away. Drag a point on the \
                 graph, or use the fields below it, to shape the curve."
                    .into()
            }),
            div()
                .flex()
                .flex_row()
                .items_center()
                .flex_wrap()
                .gap(theme.gap_small)
                .child(radio_group(theme, presets))
                .child(button(
                    theme,
                    "eq-reset",
                    "Reset",
                    cx.listener(|shell, _event, window, cx| {
                        shell.reset_equalizer(window, cx);
                    }),
                ))
                .into_any_element(),
        )
    }
}
