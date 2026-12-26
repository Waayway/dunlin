//! The Equalizer section: a graphic, parametric equalizer — up to twelve points, each a
//! peak, shelf or low/high-pass slope, dragged on a graph or dialled in by hand.
//!
//! Split into one file per piece, all driven by the same `EqualizerSettings` read fresh
//! off the hub: `graph.rs` (the canvas and its handles), `point_panel.rs` (the selected
//! point's exact fields), `preset_row.rs`, `preamp_row.rs` and `auto_headroom_row.rs`.
//! `axis.rs` is the pure, unit-tested frequency/dB/hit-test maths the graph is built on.

mod auto_headroom_row;
mod axis;
mod curve;
mod field_slider;
mod graph;
mod interaction;
mod kind_button;
mod output_row;
mod outputs_list;
mod point_panel;
mod preamp_row;
mod preset_row;

use app_core::EqEditTarget;
use gpui::{Context, IntoElement, Styled, div, prelude::*};

use crate::app::AppShell;
use crate::pages::settings::section;
use crate::theme::Theme;

impl AppShell {
    /// The Equalizer section: the output row and editing selector, the preset row, the
    /// graph, the selected point's panel, the pre-amp, and (once any exist) the list of
    /// outputs with their own EQ.
    pub(crate) fn settings_equalizer(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let settings = self.settings.current();
        let current_output = self.latest_player_state.current_output.clone();
        let has_profile = current_output
            .as_ref()
            .is_some_and(|info| settings.output_equalizers.contains_key(&info.key));
        // The edit target can go stale if its output's profile disappeared from under
        // it (removed from the outputs list, or in another window) — fall back to
        // Default rather than editing a profile that no longer exists.
        if let EqEditTarget::Output(key) = &self.eq_editor.edit_target
            && !settings.output_equalizers.contains_key(key)
        {
            self.eq_editor.edit_target = EqEditTarget::Default;
        }
        let equalizer = settings
            .target_equalizer(&self.eq_editor.edit_target)
            .clone();
        let points = equalizer.points().points;
        self.eq_editor.clamp_selection(points.len());
        let selected = self.eq_editor.selected;

        let mut rows = self.eq_output_rows(theme, current_output, has_profile, cx);
        rows.push(self.eq_preset_row(theme, &equalizer, cx));
        rows.push(self.eq_graph(theme, &equalizer, cx).into_any_element());
        if let Some(point) = points.get(selected).copied() {
            rows.push(
                self.eq_point_panel(theme, selected, point, cx)
                    .into_any_element(),
            );
        }
        rows.push(self.eq_preamp_row(theme, &equalizer, cx));
        rows.push(self.eq_auto_headroom_row(theme, &equalizer, cx));
        if let Some(list) = self.eq_outputs_list_row(theme, &settings.output_equalizers, cx) {
            rows.push(list);
        }

        section(
            theme,
            "Equalizer",
            vec![
                div()
                    .flex()
                    .flex_col()
                    .gap(theme.gap)
                    .children(rows)
                    .into_any_element(),
            ],
        )
    }
}
