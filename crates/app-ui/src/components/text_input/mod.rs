//! The shell's one text input.
//!
//! Before this, every one-line box in the app (the search box, the login redirect-url
//! box, the new-playlist name box) was a `div` showing a `String` with a `▏` glued to
//! the end and its own `on_key_down`, sharing only `paste::apply_key`. That gave no
//! caret placement, no selection, no clipboard beyond paste, and no IME — so a
//! non-Latin input method could not type into this app at all.
//!
//! The split:
//! - [`text_buffer::TextBuffer`] — all the editing, gpui-free and unit tested
//!   (graphemes, word boundaries, emoji, IME replacement ranges).
//! - [`key_action`] — the key map, as pure data.
//! - [`words`] — grapheme and word boundaries over `unicode-segmentation`.
//! - this file and `render.rs`/`ime.rs` — the gpui entity: focus, mouse, clipboard,
//!   painting and the platform `EntityInputHandler`.

mod ime;
mod key_action;
mod render;
mod text_buffer;
mod words;

use std::ops::Range;
use std::time::{Duration, Instant};

use gpui::{
    App, ClipboardItem, Context, EventEmitter, FocusHandle, Focusable, KeyDownEvent,
    MouseDownEvent, MouseMoveEvent, Pixels, SharedString, Window, px,
};

pub use key_action::{Motion, TextAction, action_for};
pub use text_buffer::TextBuffer;

/// Two clicks closer together than this are a double-click.
const DOUBLE_CLICK_WINDOW: Duration = Duration::from_millis(400);

/// The glyph a masked input shows per grapheme.
const MASK_GLYPH: char = '\u{2022}';

/// What the owner of an input hears about. Everything else (caret moves, selection,
/// clipboard) is the component's own business.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextInputEvent {
    /// The value changed. Carries it so a listener never has to read the entity back.
    Changed(String),
    /// Enter.
    Submitted(String),
    /// Escape.
    Cancelled,
}

/// Where the text was last painted, so a mouse position can be turned into a byte
/// offset. Filled during paint; `None` until the input has been on screen once.
#[derive(Clone, Default)]
pub(crate) struct LastLayout {
    /// Left edge of the text, in window coordinates, already including the scroll.
    pub(crate) text_origin_x: Pixels,
    /// x offset of every grapheme boundary, and the byte offset it belongs to.
    pub(crate) boundaries: Vec<(Pixels, usize)>,
    /// Total shaped width, so a click past the end lands at the end.
    pub(crate) width: Pixels,
}

impl LastLayout {
    /// The byte offset closest to `x` (a window coordinate).
    fn index_for_x(&self, x: Pixels) -> usize {
        let local = x - self.text_origin_x;
        let mut best = (px(f32::MAX), 0usize);
        for (offset_x, index) in &self.boundaries {
            let distance = (*offset_x - local).abs();
            if distance < best.0 {
                best = (distance, *index);
            }
        }
        best.1
    }
}

/// One line of editable text.
pub struct TextInput {
    pub(crate) buffer: TextBuffer,
    pub(crate) focus: FocusHandle,
    pub(crate) placeholder: SharedString,
    /// A password-style box: the value is shown as dots and never copied out.
    pub(crate) masked: bool,
    /// The element id, so two inputs on one screen do not collide.
    pub(crate) element_id: SharedString,
    /// The IME's marked (pre-edit) range, shown underlined.
    pub(crate) marked: Option<Range<usize>>,
    /// Horizontal scroll, for a value wider than the box.
    pub(crate) scroll_x: Pixels,
    pub(crate) last_layout: Option<LastLayout>,
    /// True between a mouse-down and the matching mouse-up, i.e. while dragging out a
    /// selection.
    dragging: bool,
    last_click: Option<(Instant, usize)>,
}

impl TextInput {
    pub fn new(element_id: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        Self {
            buffer: TextBuffer::default(),
            focus: cx.focus_handle(),
            placeholder: SharedString::default(),
            masked: false,
            element_id: element_id.into(),
            marked: None,
            scroll_x: px(0.0),
            last_layout: None,
            dragging: false,
            last_click: None,
        }
    }

    pub fn with_placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    pub fn masked(mut self) -> Self {
        self.masked = true;
        self
    }

    pub fn text(&self) -> &str {
        self.buffer.text()
    }

    pub fn is_empty(&self) -> bool {
        self.buffer.is_empty()
    }

    pub fn focus_handle(&self) -> FocusHandle {
        self.focus.clone()
    }

    pub fn is_focused(&self, window: &Window) -> bool {
        self.focus.is_focused(window)
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        self.focus.focus(window, cx);
    }

    /// Replaces the value without emitting `Changed` — for the owner pushing a value in
    /// (restoring a draft, clearing after a submit), which it already knows about.
    pub fn set_text(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.buffer.set_text(text);
        self.marked = None;
        self.scroll_x = px(0.0);
        cx.notify();
    }

    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.set_text(String::new(), cx);
    }

    /// What the box paints: the value, or dots when masked.
    pub(crate) fn display_text(&self) -> String {
        if self.masked {
            MASK_GLYPH
                .to_string()
                .repeat(self.buffer.text().chars().count())
        } else {
            self.buffer.text().to_string()
        }
    }

    pub(crate) fn emit_changed(&mut self, cx: &mut Context<Self>) {
        cx.emit(TextInputEvent::Changed(self.buffer.text().to_string()));
        cx.notify();
    }

    /// Applies one keystroke. `cx` is needed for the clipboard and for emitting.
    pub(crate) fn handle_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let action = action_for(&event.keystroke);
        self.apply(action, cx);
    }

    pub(crate) fn apply(&mut self, action: TextAction, cx: &mut Context<Self>) {
        match action {
            TextAction::Insert(text) => {
                self.buffer.insert(&text);
                self.marked = None;
                self.emit_changed(cx);
            }
            TextAction::DeleteBackward => {
                self.buffer.delete_backward();
                self.emit_changed(cx);
            }
            TextAction::DeleteForward => {
                self.buffer.delete_forward();
                self.emit_changed(cx);
            }
            TextAction::DeleteWordBackward => {
                self.buffer.delete_word_backward();
                self.emit_changed(cx);
            }
            TextAction::DeleteWordForward => {
                self.buffer.delete_word_forward();
                self.emit_changed(cx);
            }
            TextAction::Move { to, extend } => {
                match to {
                    Motion::Left => self.buffer.move_left(extend),
                    Motion::Right => self.buffer.move_right(extend),
                    Motion::WordLeft => self.buffer.move_word_left(extend),
                    Motion::WordRight => self.buffer.move_word_right(extend),
                    Motion::Home => self.buffer.move_home(extend),
                    Motion::End => self.buffer.move_end(extend),
                }
                cx.notify();
            }
            TextAction::SelectAll => {
                self.buffer.select_all();
                cx.notify();
            }
            // A masked box never hands its value to the clipboard: that is the whole
            // point of masking it.
            TextAction::Copy if !self.masked => {
                if let Some(text) = self.buffer.copy() {
                    cx.write_to_clipboard(ClipboardItem::new_string(text));
                }
            }
            TextAction::Cut if !self.masked => {
                if let Some(text) = self.buffer.cut() {
                    cx.write_to_clipboard(ClipboardItem::new_string(text));
                    self.emit_changed(cx);
                }
            }
            TextAction::Copy | TextAction::Cut => {}
            TextAction::Paste => {
                if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    self.buffer.insert(&text);
                    self.marked = None;
                    self.emit_changed(cx);
                }
            }
            TextAction::Submit => {
                cx.emit(TextInputEvent::Submitted(self.buffer.text().to_string()));
            }
            TextAction::Cancel => cx.emit(TextInputEvent::Cancelled),
            TextAction::Ignored => {}
        }
    }

    pub(crate) fn handle_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.focus(window, cx);
        let Some(layout) = self.last_layout.clone() else {
            // Never painted, so nothing to hit-test against: put the caret at the end,
            // which is where clicking an unmeasured box should land.
            self.buffer.move_end(false);
            cx.notify();
            return;
        };
        let index = layout.index_for_x(event.position.x);
        let now = Instant::now();
        let double = self.last_click.is_some_and(|(at, at_index)| {
            now.duration_since(at) <= DOUBLE_CLICK_WINDOW && at_index == index
        });
        if double {
            self.buffer.select_word_at(index);
            self.last_click = None;
        } else {
            // Shift+click extends from the existing anchor, as in every other text box.
            self.buffer.move_to(index, event.modifiers.shift);
            self.last_click = Some((now, index));
            self.dragging = true;
        }
        cx.notify();
    }

    pub(crate) fn handle_mouse_move(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        if !self.dragging {
            return;
        }
        if let Some(layout) = self.last_layout.clone() {
            let index = layout.index_for_x(event.position.x);
            self.buffer.move_to(index, true);
            cx.notify();
        }
    }

    pub(crate) fn handle_mouse_up(&mut self, _cx: &mut Context<Self>) {
        self.dragging = false;
    }
}

impl EventEmitter<TextInputEvent> for TextInput {}

impl Focusable for TextInput {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout() -> LastLayout {
        LastLayout {
            text_origin_x: px(100.0),
            // "abc" at 10px per character.
            boundaries: vec![(px(0.0), 0), (px(10.0), 1), (px(20.0), 2), (px(30.0), 3)],
            width: px(30.0),
        }
    }

    #[test]
    fn a_click_lands_on_the_nearest_boundary() {
        let layout = layout();
        assert_eq!(layout.index_for_x(px(100.0)), 0);
        assert_eq!(layout.index_for_x(px(104.0)), 0);
        assert_eq!(layout.index_for_x(px(107.0)), 1);
        // Exactly between two boundaries: the earlier one wins, so a click never jumps
        // forward past the glyph it landed on.
        assert_eq!(layout.index_for_x(px(115.0)), 1);
        assert_eq!(layout.index_for_x(px(116.0)), 2);
        assert_eq!(layout.index_for_x(px(129.0)), 3);
    }

    #[test]
    fn a_click_outside_the_text_clamps_to_an_end() {
        let layout = layout();
        assert_eq!(layout.index_for_x(px(-500.0)), 0);
        assert_eq!(layout.index_for_x(px(5_000.0)), 3);
    }

    #[test]
    fn an_unmeasured_layout_has_no_boundary_to_land_on() {
        assert_eq!(LastLayout::default().index_for_x(px(42.0)), 0);
    }
}
