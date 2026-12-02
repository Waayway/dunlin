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
mod point_panel;
mod preamp_row;
mod preset_row;

use gpui::{Context, IntoElement, Styled, div, prelude::*};

use crate::app::AppShell;
use crate::pages::settings::section;
use crate::theme::Theme;

impl AppShell {
    /// The Equalizer section: the preset row, the graph, the selected point's panel,
    /// and the pre-amp.
    pub(crate) fn settings_equalizer(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let equalizer = self.settings.current().equalizer;
        let points = equalizer.points().points;
        self.eq_editor.clamp_selection(points.len());
        let selected = self.eq_editor.selected;

        let mut rows = vec![self.eq_preset_row(theme, &equalizer, cx)];
        rows.push(self.eq_graph(theme, &equalizer, cx).into_any_element());
        if let Some(point) = points.get(selected).copied() {
            rows.push(
                self.eq_point_panel(theme, selected, point, cx)
                    .into_any_element(),
            );
        }
        rows.push(self.eq_preamp_row(theme, &equalizer, cx));
        rows.push(self.eq_auto_headroom_row(theme, &equalizer, cx));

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
