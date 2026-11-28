use std::ops::Range;

use super::words;

/// A one-line text buffer with a caret and a selection: every edit the input component
/// can perform, as plain functions over a `String` and two byte offsets.
///
/// Deliberately free of gpui, so the behaviour that is easy to get wrong (grapheme
/// clusters, word boundaries, what Backspace does to a selection) is unit tested without
/// a window, a font or an event loop. The component on top of it only translates
/// keystrokes and mouse positions into these calls.
///
/// `anchor` is where a selection started and `head` is where the caret is now; a
/// collapsed selection (`anchor == head`) is a plain caret. Both are always on a
/// grapheme-cluster boundary.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TextBuffer {
    text: String,
    anchor: usize,
    head: usize,
}

impl TextBuffer {
    pub fn new(text: impl Into<String>) -> Self {
        let text = text.into();
        let end = text.len();
        Self {
            text,
            anchor: end,
            head: end,
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    /// Replaces everything and puts the caret at the end, as clicking into a prefilled
    /// box should.
    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
        self.head = self.text.len();
        self.anchor = self.head;
    }

    pub fn clear(&mut self) {
        self.set_text(String::new());
    }

    pub fn caret(&self) -> usize {
        self.head
    }

    /// The selected byte range, low end first. Empty when there is only a caret.
    pub fn selection(&self) -> Range<usize> {
        if self.anchor <= self.head {
            self.anchor..self.head
        } else {
            self.head..self.anchor
        }
    }

    pub fn has_selection(&self) -> bool {
        self.anchor != self.head
    }

    pub fn selected_text(&self) -> &str {
        let range = self.selection();
        &self.text[range]
    }

    /// Moves the caret to `index`, extending the selection instead of collapsing it when
    /// `extend` (Shift held, or a mouse drag).
    pub fn move_to(&mut self, index: usize, extend: bool) {
        self.head = words::clamp_to_boundary(&self.text, index);
        if !extend {
            self.anchor = self.head;
        }
    }

    /// Left arrow: with a selection and no Shift, collapses to its low end rather than
    /// stepping back from it — which is what every text box does.
    pub fn move_left(&mut self, extend: bool) {
        if self.has_selection() && !extend {
            let start = self.selection().start;
            self.move_to(start, false);
            return;
        }
        let target = words::previous_boundary(&self.text, self.head);
        self.move_to(target, extend);
    }

    pub fn move_right(&mut self, extend: bool) {
        if self.has_selection() && !extend {
            let end = self.selection().end;
            self.move_to(end, false);
            return;
        }
        let target = words::next_boundary(&self.text, self.head);
        self.move_to(target, extend);
    }

    pub fn move_word_left(&mut self, extend: bool) {
        let target = words::word_start_before(&self.text, self.head);
        self.move_to(target, extend);
    }

    pub fn move_word_right(&mut self, extend: bool) {
        let target = words::word_end_after(&self.text, self.head);
        self.move_to(target, extend);
    }

    pub fn move_home(&mut self, extend: bool) {
        self.move_to(0, extend);
    }

    pub fn move_end(&mut self, extend: bool) {
        self.move_to(self.text.len(), extend);
    }

    pub fn select_all(&mut self) {
        self.anchor = 0;
        self.head = self.text.len();
    }

    pub fn select_range(&mut self, range: Range<usize>) {
        self.anchor = words::clamp_to_boundary(&self.text, range.start);
        self.head = words::clamp_to_boundary(&self.text, range.end.max(range.start));
    }

    /// Double-click: select the word under `index`.
    pub fn select_word_at(&mut self, index: usize) {
        let range = words::word_range_at(&self.text, index);
        self.select_range(range);
    }

    /// Inserts `inserted` over the selection (or at the caret), leaving the caret after
    /// it. Control characters are dropped: this is a one-line box, so a pasted newline
    /// must not become an invisible glyph in the middle of the value.
    pub fn insert(&mut self, inserted: &str) {
        let cleaned: String = inserted.chars().filter(|c| !c.is_control()).collect();
        let range = self.selection();
        self.text.replace_range(range.clone(), &cleaned);
        self.head = range.start + cleaned.len();
        self.anchor = self.head;
    }

    /// Replaces an explicit byte range, for a platform IME that addresses the text
    /// directly rather than through the caret. Out-of-range or mid-grapheme ends are
    /// clamped, so a mismatched IME range can never panic or split a character.
    pub fn replace_range(&mut self, range: Range<usize>, inserted: &str) {
        let start = words::clamp_to_boundary(&self.text, range.start);
        let end = words::clamp_to_boundary(&self.text, range.end.max(range.start));
        let cleaned: String = inserted.chars().filter(|c| !c.is_control()).collect();
        self.text.replace_range(start..end, &cleaned);
        self.head = start + cleaned.len();
        self.anchor = self.head;
    }

    /// Backspace. With a selection it deletes the selection and nothing more.
    pub fn delete_backward(&mut self) {
        if self.has_selection() {
            self.insert("");
            return;
        }
        let start = words::previous_boundary(&self.text, self.head);
        self.text.replace_range(start..self.head, "");
        self.head = start;
        self.anchor = start;
    }

    /// Delete (forward).
    pub fn delete_forward(&mut self) {
        if self.has_selection() {
            self.insert("");
            return;
        }
        let end = words::next_boundary(&self.text, self.head);
        self.text.replace_range(self.head..end, "");
        self.anchor = self.head;
    }

    /// Ctrl+Backspace.
    pub fn delete_word_backward(&mut self) {
        if self.has_selection() {
            self.insert("");
            return;
        }
        let start = words::word_start_before(&self.text, self.head);
        self.text.replace_range(start..self.head, "");
        self.head = start;
        self.anchor = start;
    }

    /// Ctrl+Delete.
    pub fn delete_word_forward(&mut self) {
        if self.has_selection() {
            self.insert("");
            return;
        }
        let end = words::word_end_after(&self.text, self.head);
        self.text.replace_range(self.head..end, "");
        self.anchor = self.head;
    }

    /// Cut: the removed text, for the clipboard. `None` when nothing was selected, so
    /// Ctrl+X on an empty selection leaves the clipboard alone instead of clearing it.
    pub fn cut(&mut self) -> Option<String> {
        if !self.has_selection() {
            return None;
        }
        let taken = self.selected_text().to_string();
        self.insert("");
        Some(taken)
    }

    /// Copy: the selected text, or `None` when nothing is selected.
    pub fn copy(&self) -> Option<String> {
        self.has_selection()
            .then(|| self.selected_text().to_string())
    }
}

#[cfg(test)]
mod tests;
