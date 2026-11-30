use app_core::{EQ_BAND_COUNT, EqBandGains, EqPreset, EqualizerSettings, eq_band_label};
use gpui::{AnyElement, Context, IntoElement, Styled, div, prelude::*};

use crate::app::AppShell;
use crate::theme::Theme;

use super::controls::{radio_group, radio_row};
use super::{section, setting_row};

impl AppShell {
    /// The Equalizer section: the presets, then one compact row per band.
    ///
    /// Its own section rather than more rows in Playback: it is eleven controls, and the
    /// Playback card is already the longest on the page. The order inside it mirrors how
    /// it is used — pick a preset, then adjust a band, which lands on Custom.
    pub(crate) fn settings_equalizer(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let equalizer = self.settings.current().equalizer;
        let rows = vec![
            self.preset_row(theme, equalizer, cx),
            self.band_rows(theme, equalizer, cx),
        ];
        section(theme, "Equalizer", rows)
    }

    /// The seven presets as one radio group. Clicking Custom plays the drawn curve;
    /// clicking a named one leaves that curve in the file, so Flat is an A/B switch.
    fn preset_row(
        &mut self,
        theme: &Theme,
        equalizer: EqualizerSettings,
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
                    shell.edit_settings(
                        |settings| settings.equalizer = settings.equalizer.with_preset(preset),
                        cx,
                    );
                }),
            ));
        }
        setting_row(
            theme,
            "Preset",
            Some(if equalizer.is_flat() {
                "Flat: the equalizer is bypassed and tracks play exactly as mastered.".into()
            } else {
                "Applies to everything that plays, straight away. Boosting a band also \
                 lowers the whole track a little, so the loudest part of the curve still \
                 fits — turn the volume up rather than every band."
                    .into()
            }),
            radio_group(theme, presets),
        )
    }

    /// The ten bands, each a label and a −/value/+ triple, stacked in one row of the card.
    ///
    /// Compact rows rather than ten `setting_row`s: ten labelled sections with their own
    /// explanations would be most of the page, and what matters per band is only the
    /// number.
    fn band_rows(
        &mut self,
        theme: &Theme,
        equalizer: EqualizerSettings,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let gains = equalizer.bands();
        let bands: Vec<AnyElement> = (0..EQ_BAND_COUNT)
            .map(|index| self.band_row(theme, index, gains, cx))
            .collect();
        setting_row(
            theme,
            "Bands",
            Some(
                format!(
                    "Each band moves by 1 dB a click, between {} and {:+} dB. Moving one \
                     switches the preset to Custom and keeps the rest of the curve.",
                    EqBandGains::MIN_DB,
                    EqBandGains::MAX_DB
                )
                .into(),
            ),
            div()
                .flex()
                .flex_col()
                .gap(theme.gap_small)
                .children(bands)
                .into_any_element(),
        )
    }

    fn band_row(
        &mut self,
        theme: &Theme,
        index: usize,
        gains: EqBandGains,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let step = move |delta: i16| {
            move |shell: &mut AppShell,
                  _: &gpui::ClickEvent,
                  _: &mut gpui::Window,
                  cx: &mut Context<AppShell>| {
                shell.edit_settings(
                    |settings| settings.equalizer = settings.equalizer.stepped(index, delta),
                    cx,
                );
            }
        };
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme.gap_small)
            .child(
                div()
                    // `flex_none` on both fixed columns: a flex row shrinks its children
                    // to fit, and a shrunk "31.5 Hz" wraps onto two lines and makes that
                    // one band's row taller than the other nine.
                    .flex_none()
                    .w(theme.eq_band_label_width)
                    .text_right()
                    .text_color(theme.text_muted)
                    .child(eq_band_label(index)),
            )
            .child(radio_row(
                theme,
                format!("eq-band-{index}-down"),
                "−",
                false,
                cx.listener(step(-1)),
            ))
            .child(
                div()
                    .flex_none()
                    .w(theme.eq_band_value_width)
                    .text_center()
                    .text_color(theme.text)
                    .child(gains.label(index)),
            )
            .child(radio_row(
                theme,
                format!("eq-band-{index}-up"),
                "+",
                false,
                cx.listener(step(1)),
            ))
            .into_any_element()
    }
}
