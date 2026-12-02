use app_core::{EqEditTarget, OutputInfo};
use gpui::{AnyElement, Context, IntoElement, Styled, div, prelude::*};

use crate::app::AppShell;
use crate::pages::settings::{button, radio_group, radio_row, setting_row};
use crate::theme::Theme;

impl AppShell {
    /// Two rows above the graph: which output is in use right now, and the
    /// Default/This-output selector that decides which profile the rest of the
    /// section's controls edit — plus the toggle that creates or removes that output's
    /// own profile, and the note for when Default is on screen but not what is playing.
    pub(super) fn eq_output_rows(
        &mut self,
        theme: &Theme,
        current_output: Option<OutputInfo>,
        has_profile: bool,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let Some(info) = current_output else {
            return vec![
                div()
                    .text_color(theme.text)
                    .child("Output: not known yet")
                    .into_any_element(),
                div()
                    .text_color(theme.text_muted)
                    .child("Play something to find out which output is in use.")
                    .into_any_element(),
            ];
        };

        let target = self.eq_editor.edit_target.clone();
        let is_default = target == EqEditTarget::Default;
        let on_this_output = target == EqEditTarget::Output(info.key.clone());

        let selector = radio_group(
            theme,
            vec![
                radio_row(
                    theme,
                    "eq-target-default",
                    "Default",
                    is_default,
                    cx.listener(|shell, _event, _window, cx| {
                        shell.set_eq_edit_target(EqEditTarget::Default, cx);
                    }),
                ),
                radio_row(theme, "eq-target-output", "This output", on_this_output, {
                    let key = info.key.clone();
                    cx.listener(move |shell, _event, _window, cx| {
                        shell.set_eq_edit_target(EqEditTarget::Output(key.clone()), cx);
                    })
                }),
            ],
        );

        let toggle = if has_profile {
            button(
                theme,
                "eq-use-default-for-output",
                format!("Use the default EQ for {}", info.label),
                {
                    let key = info.key.clone();
                    cx.listener(move |shell, _event, _window, cx| {
                        shell.use_default_eq_for_output(key.clone(), cx);
                    })
                },
            )
        } else {
            button(
                theme,
                "eq-use-separate-for-output",
                format!("Use a separate EQ for {}", info.label),
                cx.listener(|shell, _event, _window, cx| {
                    shell.use_separate_eq_for_current_output(cx);
                }),
            )
        };

        let mut editing = div()
            .flex()
            .flex_col()
            .gap(theme.gap_small)
            .child(selector)
            .child(toggle);
        if is_default && has_profile {
            editing = editing.child(div().text_color(theme.text_muted).child(format!(
                "{} has its own EQ, so this one is not in use right now.",
                info.label
            )));
        }

        vec![
            div()
                .text_color(theme.text)
                .child(format!("Output: {} ({})", info.label, info.kind.label()))
                .into_any_element(),
            setting_row(theme, "Editing", None, editing.into_any_element()),
        ]
    }
}
