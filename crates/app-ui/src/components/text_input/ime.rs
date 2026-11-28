//! The platform text-input side: `EntityInputHandler` is what makes an input method
//! (fcitx/ibus on Linux, the macOS IME, Windows IMM) able to type into this box at all.
//!
//! The platform addresses the text in **UTF-16** code units; the buffer works in UTF-8
//! byte offsets. Every method here converts at the boundary and nowhere else, and every
//! conversion clamps rather than panicking: a platform that hands over a stale range
//! (easy to do, since it sees the text one repaint behind) must not take the app down.

use std::ops::Range;

use gpui::{Bounds, Context, Pixels, UTF16Selection, Window, point, size};

use super::TextInput;

/// UTF-8 byte offset -> UTF-16 code-unit offset.
fn to_utf16(text: &str, byte_offset: usize) -> usize {
    let byte_offset = byte_offset.min(text.len());
    text[..byte_offset]
        .chars()
        .map(char::len_utf16)
        .sum::<usize>()
}

/// UTF-16 code-unit offset -> UTF-8 byte offset, clamped into `text` and onto a
/// character boundary.
fn from_utf16(text: &str, utf16_offset: usize) -> usize {
    let mut seen = 0;
    for (byte_offset, ch) in text.char_indices() {
        if seen >= utf16_offset {
            return byte_offset;
        }
        seen += ch.len_utf16();
    }
    text.len()
}

fn range_from_utf16(text: &str, range: &Range<usize>) -> Range<usize> {
    let start = from_utf16(text, range.start);
    let end = from_utf16(text, range.end.max(range.start));
    start..end
}

impl gpui::EntityInputHandler for TextInput {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        adjusted_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let text = self.buffer.text();
        let range = range_from_utf16(text, &range_utf16);
        *adjusted_range = Some(to_utf16(text, range.start)..to_utf16(text, range.end));
        Some(text[range].to_string())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let text = self.buffer.text();
        let selection = self.buffer.selection();
        Some(UTF16Selection {
            range: to_utf16(text, selection.start)..to_utf16(text, selection.end),
            // `head` behind `anchor` means the user selected backwards, which is what
            // the platform needs to place its own candidate window.
            reversed: self.buffer.caret() == selection.start && !selection.is_empty(),
        })
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        let text = self.buffer.text();
        self.marked
            .as_ref()
            .map(|range| to_utf16(text, range.start)..to_utf16(text, range.end))
    }

    fn unmark_text(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        self.marked = None;
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        text: &str,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // No range means "the marked text, or else the selection" — committing a
        // composition replaces what was being composed, not what was selected before it
        // started.
        let target = range_utf16
            .map(|range| range_from_utf16(self.buffer.text(), &range))
            .or_else(|| self.marked.clone());
        match target {
            Some(range) => self.buffer.replace_range(range, text),
            None => self.buffer.insert(text),
        }
        self.marked = None;
        self.emit_changed(cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_range_utf16: Option<Range<usize>>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let target = range_utf16
            .map(|range| range_from_utf16(self.buffer.text(), &range))
            .or_else(|| self.marked.clone())
            .unwrap_or_else(|| self.buffer.selection());
        let start = target.start;
        self.buffer.replace_range(target, new_text);
        // What is still composing, so `render` can underline it.
        self.marked = (!new_text.is_empty()).then(|| start..start + new_text.len());
        if let Some(selected) = new_selected_range_utf16 {
            let within = &self.buffer.text()[start..];
            let relative = range_from_utf16(within, &selected);
            self.buffer
                .select_range(start + relative.start..start + relative.end);
        }
        self.emit_changed(cx);
    }

    /// Where to put the platform's candidate window: at the start of `range_utf16`, on
    /// the text's own baseline.
    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        element_bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let layout = self.last_layout.as_ref()?;
        let byte_offset = from_utf16(self.buffer.text(), range_utf16.start);
        let x = layout
            .boundaries
            .iter()
            .find(|(_, index)| *index >= byte_offset)
            .map(|(x, _)| *x)
            .unwrap_or(layout.width);
        Some(Bounds::new(
            point(layout.text_origin_x + x, element_bounds.origin.y),
            size(gpui::px(1.0), element_bounds.size.height),
        ))
    }

    fn character_index_for_point(
        &mut self,
        point: gpui::Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        let layout = self.last_layout.as_ref()?;
        let byte_offset = layout.index_for_x(point.x);
        Some(to_utf16(self.buffer.text(), byte_offset))
    }

    fn set_selected_text_range(
        &mut self,
        range_utf16: Range<usize>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range_from_utf16(self.buffer.text(), &range_utf16);
        self.buffer.select_range(range);
        cx.notify();
    }

    fn text_length_utf16(
        &mut self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        let text = self.buffer.text();
        Some(to_utf16(text, text.len()))
    }

    fn text_input_configuration(
        &mut self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> gpui::TextInputConfiguration {
        gpui::TextInputConfiguration {
            // A one-line box: the soft keyboard's return key should submit, which is
            // also what Enter does here.
            input_action: gpui::TextInputAction::Done,
            ..Default::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A non-BMP character is two UTF-16 code units and four UTF-8 bytes — the case
    /// where a naive "offsets are offsets" conversion silently corrupts the text.
    const EMOJI: &str = "\u{1F3B5}";

    #[test]
    fn utf16_and_utf8_offsets_convert_both_ways() {
        let text = format!("a{EMOJI}b");
        assert_eq!(to_utf16(&text, 0), 0);
        assert_eq!(to_utf16(&text, 1), 1);
        assert_eq!(to_utf16(&text, 1 + EMOJI.len()), 3);
        assert_eq!(to_utf16(&text, text.len()), 4);

        assert_eq!(from_utf16(&text, 0), 0);
        assert_eq!(from_utf16(&text, 1), 1);
        assert_eq!(from_utf16(&text, 3), 1 + EMOJI.len());
        assert_eq!(from_utf16(&text, 4), text.len());
    }

    #[test]
    fn an_offset_inside_a_surrogate_pair_lands_on_the_character() {
        let text = EMOJI.to_string();
        // Code unit 1 is the low surrogate: there is no byte boundary there, so it has
        // to clamp to the end of the character rather than split it.
        assert_eq!(from_utf16(&text, 1), text.len());
    }

    #[test]
    fn out_of_range_offsets_clamp_instead_of_panicking() {
        let text = "abc";
        assert_eq!(to_utf16(text, 999), 3);
        assert_eq!(from_utf16(text, 999), 3);
        assert_eq!(range_from_utf16(text, &(99..200)), 3..3);
        // A reversed range becomes empty at its start (the `Range` is built by hand so
        // clippy does not see a literal empty range here).
        let reversed = Range { start: 2, end: 1 };
        assert_eq!(range_from_utf16(text, &reversed), 2..2);
    }

    #[test]
    fn combining_characters_count_as_their_code_units() {
        // "e" + U+0301: 3 bytes, 2 UTF-16 code units.
        let text = "e\u{301}";
        assert_eq!(to_utf16(text, text.len()), 2);
        assert_eq!(from_utf16(text, 2), text.len());
    }
}
