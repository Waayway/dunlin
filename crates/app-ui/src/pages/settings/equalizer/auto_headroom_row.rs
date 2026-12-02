use app_core::EqualizerSettings;
use gpui::{AnyElement, Context};

use crate::app::AppShell;
use crate::pages::settings::{setting_row, toggle_row};
use crate::theme::Theme;

impl AppShell {
    /// The automatic-headroom toggle, under the pre-amp row: off (the default) keeps a
    /// boosted band at its own full gain, on turns the whole signal down by the curve's
    /// own peak boost — the behaviour the equalizer had before this control existed.
    pub(super) fn eq_auto_headroom_row(
        &mut self,
        theme: &Theme,
        equalizer: &EqualizerSettings,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let auto_headroom = equalizer.auto_headroom;
        setting_row(
            theme,
            "Automatic headroom",
            Some(
                "Turns the whole signal down by the bands' own peak boost so nothing \
                 can clip on its own — but that means pushing a band up can make the \
                 music quieter overall. Off (the default) keeps a boosted band at its \
                 own gain; a peak above full scale is still caught, just by limiting it \
                 rather than by turning everything down ahead of time."
                    .into(),
            ),
            toggle_row(
                theme,
                "eq-auto-headroom",
                auto_headroom,
                cx.listener(move |shell, _event, _window, cx| {
                    shell.set_eq_auto_headroom(!auto_headroom, cx);
                }),
            ),
        )
    }
}
