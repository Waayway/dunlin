//! The settings page: one section per concern, each in its own file, all of them built
//! out of the same four small controls in `controls.rs` so a new section never has to
//! invent a radio row or a slider.
//!
//! Nothing here reads or writes the config file directly. Every control calls
//! `AppShell::edit_settings`, which updates the `SettingsHub` (broadcasting to the
//! theme, the player and this page), applies the live consequences and schedules one
//! debounced save — see `settings_action.rs`.

mod about;
mod account;
mod appearance;
mod blocked;
mod controls;
mod equalizer;
mod integrations;
mod keyboard;
mod library;
mod playback;
mod storage;

use gpui::{Context, IntoElement, Styled, div, prelude::*};

use crate::app::AppShell;
use crate::theme::Theme;
use crate::theme::type_scale::TypeScaleExt;

pub(crate) use controls::{button, radio_group, radio_row, section, setting_row, toggle_row};

impl AppShell {
    pub(crate) fn render_settings(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let error = self.settings_error.clone();
        div()
            .flex()
            .flex_col()
            .gap(theme.gap)
            .p(theme.page_padding)
            .child(div().text_color(theme.text).type_title1().child("Settings"))
            .children(error.map(|message| {
                div()
                    .text_color(theme.danger)
                    .child(format!("Settings could not be saved: {message}"))
            }))
            .children(self.settings_account(theme, cx))
            .child(self.settings_playback(theme, cx))
            .child(self.settings_equalizer(theme, cx))
            .child(self.settings_appearance(theme, cx))
            .child(self.settings_keyboard(theme, cx))
            .child(self.settings_storage(theme, cx))
            .child(self.settings_library(theme, cx))
            .child(self.settings_blocked(theme, cx))
            .child(self.settings_integrations(theme, cx))
            .child(self.settings_about(theme, cx))
    }
}
