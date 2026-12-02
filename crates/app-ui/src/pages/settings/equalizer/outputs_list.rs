use std::collections::BTreeMap;

use app_core::{OutputEq, OutputKey};
use gpui::{AnyElement, Context, IntoElement, Styled, div, prelude::*};

use crate::app::AppShell;
use crate::pages::settings::{button, setting_row};
use crate::theme::Theme;

impl AppShell {
    /// "Outputs with their own EQ": one row per profile (label, kind, Remove), so a
    /// car or a pair of headphones that is no longer connected can still be cleaned up.
    /// `None` while the map is empty — nobody has split an output off yet.
    pub(super) fn eq_outputs_list_row(
        &mut self,
        theme: &Theme,
        output_equalizers: &BTreeMap<OutputKey, OutputEq>,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if output_equalizers.is_empty() {
            return None;
        }
        let mut rows = Vec::new();
        for (key, profile) in output_equalizers {
            let key = key.clone();
            rows.push(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(theme.gap_small)
                    .child(
                        div()
                            .text_color(theme.text)
                            .child(format!("{} ({})", profile.label, profile.kind.label())),
                    )
                    .child(button(
                        theme,
                        format!("eq-remove-output-{}", key.as_str()),
                        "Remove",
                        cx.listener(move |shell, _event, _window, cx| {
                            shell.use_default_eq_for_output(key.clone(), cx);
                        }),
                    ))
                    .into_any_element(),
            );
        }
        Some(setting_row(
            theme,
            "Outputs with their own EQ",
            None,
            div()
                .flex()
                .flex_col()
                .gap(theme.gap_small)
                .children(rows)
                .into_any_element(),
        ))
    }
}
