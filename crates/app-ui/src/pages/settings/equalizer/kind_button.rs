//! The Type row's five icon buttons and the pure rule for what switching kind does to
//! a point's gain/Q — split out of `point_panel.rs` so that file stays about laying
//! out the panel, not about band-kind bookkeeping.

use app_core::{BandKind, EqPoint};
use gpui::component::Icon;
use gpui::{AnyElement, IntoElement, SharedString, Styled, div, prelude::*};

use crate::assets::{
    EQ_HIGH_PASS_ICON_PATH, EQ_HIGH_SHELF_ICON_PATH, EQ_LOW_PASS_ICON_PATH, EQ_LOW_SHELF_ICON_PATH,
    EQ_PEAK_ICON_PATH,
};
use crate::components::icon::icon;
use crate::components::tooltip::simple_tooltip;
use crate::theme::Theme;

/// The default Q a brand-new peak/shelf point gets — switching *to* a low/high-pass
/// only resets Q away from this (see [`switch_kind`]) when it is still sitting there,
/// never overriding a Q the owner dialled in by hand.
const PEAKING_DEFAULT_Q: f32 = 1.41;
/// The flat (Butterworth) low/high-pass Q — no resonance bump before the rolloff.
const CUTOFF_DEFAULT_Q: f32 = 0.707;

/// `point` with its kind switched to `kind`: a low-pass/high-pass has no gain, so the
/// stored field is zeroed rather than left showing a stale number nobody can edit
/// (`BandKind::uses_gain`), and its Q resets to the flat Butterworth default *only* if
/// it was still sitting at the peaking default — a Q the owner already changed by hand
/// survives the switch.
pub(super) fn switch_kind(point: EqPoint, kind: BandKind) -> EqPoint {
    let mut next = EqPoint { kind, ..point };
    if !kind.uses_gain() {
        next.gain_db = 0.0;
        if (point.q - PEAKING_DEFAULT_Q).abs() < 1e-3 {
            next.q = CUTOFF_DEFAULT_Q;
        }
    }
    next
}

/// Which glyph a kind's type button draws — original artwork registered in
/// `assets.rs`, not part of gpui-kit's Lucide bundle.
fn icon_path_for_kind(kind: BandKind) -> &'static str {
    match kind {
        BandKind::Peak => EQ_PEAK_ICON_PATH,
        BandKind::LowShelf => EQ_LOW_SHELF_ICON_PATH,
        BandKind::HighShelf => EQ_HIGH_SHELF_ICON_PATH,
        BandKind::LowPass => EQ_LOW_PASS_ICON_PATH,
        BandKind::HighPass => EQ_HIGH_PASS_ICON_PATH,
    }
}

/// One of the Type row's five buttons: a filter-response glyph, no text, selected one
/// filled with the accent colour — `radio_row`'s look, minus the label, plus a tooltip
/// naming the kind since the glyph alone is this small.
pub(super) fn eq_kind_button(
    theme: &Theme,
    id: impl Into<SharedString>,
    kind: BandKind,
    selected: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> AnyElement {
    div()
        .id(id.into())
        .flex()
        .items_center()
        .justify_center()
        .size(theme.icon_button_size)
        .rounded(theme.radius_small)
        .cursor_pointer()
        .border_1()
        .border_color(if selected { theme.accent } else { theme.border })
        .bg(if selected {
            theme.accent
        } else {
            theme.surface
        })
        .when(!selected, |row| {
            row.hover(|row| row.bg(theme.surface_hover))
        })
        .on_click(on_click)
        .child(icon(
            Icon::default().path(icon_path_for_kind(kind)),
            theme.icon_size,
            if selected {
                theme.accent_text
            } else {
                theme.text
            },
        ))
        .tooltip(simple_tooltip(kind.label()))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switching_a_default_peak_to_low_pass_flattens_its_q_and_zeroes_its_gain() {
        let peak = EqPoint::new(BandKind::Peak, 1_000.0, 6.0, PEAKING_DEFAULT_Q, true);
        let switched = switch_kind(peak, BandKind::LowPass);
        assert_eq!(switched.kind, BandKind::LowPass);
        assert_eq!(switched.q, CUTOFF_DEFAULT_Q);
        assert_eq!(switched.gain_db, 0.0);
    }

    #[test]
    fn switching_a_hand_tuned_q_to_low_pass_leaves_the_q_alone() {
        let peak = EqPoint::new(BandKind::Peak, 1_000.0, 6.0, 4.0, true);
        let switched = switch_kind(peak, BandKind::HighPass);
        assert_eq!(switched.q, 4.0);
    }

    #[test]
    fn switching_between_gain_kinds_keeps_the_gain_and_q() {
        let shelf = EqPoint::new(BandKind::LowShelf, 200.0, 6.0, 1.0, true);
        let switched = switch_kind(shelf, BandKind::Peak);
        assert_eq!(switched.gain_db, 6.0);
        assert_eq!(switched.q, 1.0);
    }
}
