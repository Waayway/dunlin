use app_core::EqEditTarget;

/// What the Equalizer section's graph is in the middle of: session-only, never
/// persisted — what is persisted is the curve itself.
#[derive(Debug)]
pub(crate) struct EqEditorState {
    /// Which profile the graph and the rest of the controls read and write —
    /// `app_core::EqEditTarget::Default` or a particular output's own. Set at startup
    /// from `EqEditTarget::initial` and from then on only by the Editing selector and
    /// the "use a separate/default EQ" toggle (`equalizer_action.rs`).
    pub(crate) edit_target: EqEditTarget,
    /// The point the detail panel below the graph shows, and that the keyboard and the
    /// Remove button act on. Clamped back into range by the settings page itself
    /// whenever the point count changes under it.
    pub(crate) selected: usize,
    /// The point a mouse-down on a handle is dragging, if any. Whether the drag moves
    /// frequency/gain or Q is not stored here — it is read straight off the current
    /// move event's Shift key, so letting go of Shift mid-drag switches back
    /// immediately instead of waiting for a new drag to start.
    pub(crate) drag: Option<usize>,
    /// Whether the pointer is currently over a handle or close enough to the curve to
    /// grab it, updated on every mouse move over the graph — purely for the cursor
    /// (grab vs. the graph's own crosshair); dragging itself reads `drag`, not this.
    pub(crate) hover_grabbable: bool,
}

impl EqEditorState {
    pub(crate) fn new(edit_target: EqEditTarget) -> Self {
        Self {
            edit_target,
            selected: 0,
            drag: None,
            hover_grabbable: false,
        }
    }

    /// Keeps the selection inside `0..point_count`, for after a point was added or
    /// removed out from under it. A selection past the end lands on the last point
    /// rather than on 0, so removing the point after the selected one does not jump the
    /// panel back to the start of the list.
    pub(crate) fn clamp_selection(&mut self, point_count: usize) {
        if point_count == 0 {
            self.selected = 0;
        } else if self.selected >= point_count {
            self.selected = point_count - 1;
        }
    }
}

impl Default for EqEditorState {
    fn default() -> Self {
        Self::new(EqEditTarget::Default)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fresh_editor_has_nothing_selected_past_the_first_point_and_is_not_dragging() {
        let editor = EqEditorState::default();
        assert_eq!(editor.selected, 0);
        assert_eq!(editor.drag, None);
        assert!(!editor.hover_grabbable);
    }

    #[test]
    fn clamping_pulls_a_stale_selection_back_to_the_last_point() {
        let mut editor = EqEditorState {
            selected: 5,
            ..Default::default()
        };
        editor.clamp_selection(3);
        assert_eq!(editor.selected, 2);
        editor.clamp_selection(0);
        assert_eq!(editor.selected, 0);
    }

    #[test]
    fn clamping_leaves_an_in_range_selection_alone() {
        let mut editor = EqEditorState {
            selected: 1,
            ..Default::default()
        };
        editor.clamp_selection(3);
        assert_eq!(editor.selected, 1);
    }
}
