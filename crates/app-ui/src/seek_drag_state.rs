/// A mouse interaction with the seek bar (D-13).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum SeekDragAction {
    /// Mouse-down on the rail, or a mouse-move while already dragging — both just move
    /// the local preview, carrying a fraction already clamped to the rail's own bounds.
    Move(f32),
    /// Mouse-up: the one point a real seek happens.
    Release,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum SeekDragIntent {
    /// A real `Player::seek`, carrying the fraction the drag ended on.
    Seek(f32),
}

/// `drag` is the in-flight preview fraction (`None` outside a drag). Pure, so the
/// regression the brief called out is unit-testable without a window: a real seek — and
/// the DASH fetch restart it causes — used to fire on every pixel of mouse movement;
/// here `Move` only ever updates the returned preview, never emits an intent, and
/// `Release` is the only action that can produce one, and only when a drag was actually
/// in progress (a stray mouse-up with no preceding `Move` does nothing).
pub(crate) fn reduce(
    drag: Option<f32>,
    action: SeekDragAction,
) -> (Option<f32>, Option<SeekDragIntent>) {
    match action {
        SeekDragAction::Move(fraction) => (Some(fraction.clamp(0.0, 1.0)), None),
        SeekDragAction::Release => (None, drag.map(SeekDragIntent::Seek)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_move_only_updates_the_preview() {
        let (drag, intent) = reduce(None, SeekDragAction::Move(0.3));
        assert_eq!(drag, Some(0.3));
        assert_eq!(intent, None, "a move must never itself dispatch a seek");
    }

    #[test]
    fn repeated_moves_never_emit_an_intent() {
        let (drag, _) = reduce(None, SeekDragAction::Move(0.2));
        let (drag, intent) = reduce(drag, SeekDragAction::Move(0.6));
        assert_eq!(drag, Some(0.6));
        assert_eq!(intent, None);
    }

    #[test]
    fn a_move_fraction_is_clamped_into_range() {
        let (drag, _) = reduce(None, SeekDragAction::Move(1.4));
        assert_eq!(drag, Some(1.0));
        let (drag, _) = reduce(None, SeekDragAction::Move(-0.4));
        assert_eq!(drag, Some(0.0));
    }

    #[test]
    fn release_after_a_drag_seeks_once_to_the_last_preview() {
        let (drag, _) = reduce(None, SeekDragAction::Move(0.3));
        let (drag, _) = reduce(drag, SeekDragAction::Move(0.55));
        let (drag, intent) = reduce(drag, SeekDragAction::Release);
        assert_eq!(drag, None, "the drag must end");
        assert_eq!(intent, Some(SeekDragIntent::Seek(0.55)));
    }

    #[test]
    fn a_release_with_no_drag_in_progress_does_nothing() {
        let (drag, intent) = reduce(None, SeekDragAction::Release);
        assert_eq!(drag, None);
        assert_eq!(intent, None, "a stray mouse-up must not seek anywhere");
    }
}
