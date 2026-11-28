//! Word and grapheme boundaries. No gpui here: this is the part `TextBuffer` is built
//! out of, and all of it is directly unit testable.

use unicode_segmentation::UnicodeSegmentation;

/// The nearest grapheme-cluster boundary at or before `index`. Clamps into the string,
/// so no caller has to guard an index that came from a stale layout or a platform IME.
pub fn clamp_to_boundary(text: &str, index: usize) -> usize {
    if index >= text.len() {
        return text.len();
    }
    let mut last = 0;
    for (offset, _) in text.grapheme_indices(true) {
        if offset > index {
            return last;
        }
        last = offset;
    }
    last
}

/// The boundary one grapheme cluster before `index` (not one `char`: "é" written as
/// `e` + U+0301, or a flag emoji, is one cursor step).
pub fn previous_boundary(text: &str, index: usize) -> usize {
    let index = clamp_to_boundary(text, index);
    text.grapheme_indices(true)
        .map(|(offset, _)| offset)
        .take_while(|offset| *offset < index)
        .last()
        .unwrap_or(0)
}

/// The boundary one grapheme cluster after `index`.
pub fn next_boundary(text: &str, index: usize) -> usize {
    let index = clamp_to_boundary(text, index);
    text.grapheme_indices(true)
        .map(|(offset, grapheme)| offset + grapheme.len())
        .find(|end| *end > index)
        .unwrap_or(text.len())
}

/// Whether a word-boundary chunk is a word rather than spaces or punctuation.
fn is_word(chunk: &str) -> bool {
    chunk.chars().any(|c| c.is_alphanumeric() || c == '_')
}

/// The start of the word a Ctrl+Left from `index` lands on: skip any run of
/// non-word characters immediately behind the caret, then the word behind that.
pub fn word_start_before(text: &str, index: usize) -> usize {
    let index = clamp_to_boundary(text, index);
    let mut target = 0;
    for (offset, chunk) in text.split_word_bound_indices() {
        if offset >= index {
            break;
        }
        if is_word(chunk) {
            target = offset;
        }
    }
    // Nothing but separators behind the caret: go to the start of the line, which is
    // what every editor does rather than refusing to move.
    target
}

/// The end of the word a Ctrl+Right from `index` lands on.
pub fn word_end_after(text: &str, index: usize) -> usize {
    let index = clamp_to_boundary(text, index);
    for (offset, chunk) in text.split_word_bound_indices() {
        let end = offset + chunk.len();
        if end > index && is_word(chunk) {
            return end;
        }
    }
    text.len()
}

/// The word under `index`, for a double-click. Falls back to the run of separators when
/// the click landed between words, so a double-click always selects *something*
/// contiguous rather than nothing.
pub fn word_range_at(text: &str, index: usize) -> std::ops::Range<usize> {
    let index = clamp_to_boundary(text, index);
    let mut fallback = index..index;
    for (offset, chunk) in text.split_word_bound_indices() {
        let end = offset + chunk.len();
        if index >= offset && index < end {
            return offset..end;
        }
        if end == index {
            fallback = offset..end;
        }
    }
    fallback
}

#[cfg(test)]
mod tests {
    use super::*;

    /// "e" + combining acute, then a ZWJ family emoji: one grapheme each, several bytes.
    const COMBINING: &str = "e\u{301}x";
    const FAMILY: &str = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";

    #[test]
    fn a_combining_character_is_one_cursor_step() {
        // "e" (1) + U+0301 (2 bytes) = one grapheme of 3 bytes, then "x".
        assert_eq!(next_boundary(COMBINING, 0), 3);
        assert_eq!(previous_boundary(COMBINING, 3), 0);
        assert_eq!(next_boundary(COMBINING, 3), 4);
        assert_eq!(previous_boundary(COMBINING, 4), 3);
    }

    #[test]
    fn an_emoji_sequence_is_one_cursor_step() {
        let text = format!("a{FAMILY}b");
        assert_eq!(next_boundary(&text, 0), 1);
        let after_emoji = next_boundary(&text, 1);
        assert_eq!(after_emoji, 1 + FAMILY.len());
        assert_eq!(previous_boundary(&text, after_emoji), 1);
    }

    #[test]
    fn boundaries_saturate_at_both_ends() {
        assert_eq!(previous_boundary("abc", 0), 0);
        assert_eq!(next_boundary("abc", 3), 3);
        assert_eq!(next_boundary("abc", 99), 3);
        assert_eq!(previous_boundary("", 0), 0);
        assert_eq!(next_boundary("", 0), 0);
    }

    #[test]
    fn an_index_inside_a_grapheme_is_clamped_down_to_its_start() {
        // 1 and 2 are inside the "e" + combining acute cluster.
        assert_eq!(clamp_to_boundary(COMBINING, 1), 0);
        assert_eq!(clamp_to_boundary(COMBINING, 2), 0);
        assert_eq!(clamp_to_boundary(COMBINING, 3), 3);
        assert_eq!(clamp_to_boundary(COMBINING, 99), COMBINING.len());
    }

    #[test]
    fn word_moves_skip_the_separators_in_between() {
        let text = "hello  world again";
        assert_eq!(word_start_before(text, text.len()), 13); // start of "again"
        assert_eq!(word_start_before(text, 13), 7); // start of "world"
        assert_eq!(word_start_before(text, 7), 0);
        assert_eq!(word_start_before(text, 0), 0);

        assert_eq!(word_end_after(text, 0), 5); // end of "hello"
        assert_eq!(word_end_after(text, 5), 12); // end of "world"
        assert_eq!(word_end_after(text, 12), text.len());
        assert_eq!(word_end_after(text, text.len()), text.len());
    }

    #[test]
    fn a_leading_separator_run_moves_to_the_start_not_nowhere() {
        assert_eq!(word_start_before("   abc", 3), 0);
    }

    #[test]
    fn a_hyphen_splits_a_word_but_a_dot_between_letters_does_not() {
        // UAX#29's own rule (WB6/WB7): a full stop between letters stays inside the
        // word, a hyphen does not. Good for this app — Ctrl+Left in the login paste box
        // treats `tidal.com` as one word rather than three.
        let text = "a.b-c";
        assert_eq!(word_end_after(text, 0), 3);
        assert_eq!(word_start_before(text, text.len()), 4);
        assert_eq!(word_range_at("tidal.com/browse", 2), 0.."tidal.com".len());
    }

    #[test]
    fn an_underscore_keeps_an_identifier_together() {
        let text = "snake_case word";
        assert_eq!(word_end_after(text, 0), 10);
        assert_eq!(word_range_at(text, 3), 0..10);
    }

    #[test]
    fn double_click_selects_the_word_under_the_caret() {
        let text = "hello world";
        assert_eq!(word_range_at(text, 0), 0..5);
        assert_eq!(word_range_at(text, 4), 0..5);
        assert_eq!(word_range_at(text, 6), 6..11);
        // Between the two words: the separator run, so something contiguous is selected.
        assert_eq!(word_range_at(text, 5), 5..6);
        // Past the end: the last word.
        assert_eq!(word_range_at(text, text.len()), 6..11);
        assert_eq!(word_range_at("", 0), 0..0);
    }

    #[test]
    fn word_moves_work_on_non_ascii_words() {
        let text = "héllo wörld";
        assert_eq!(word_end_after(text, 0), "héllo".len());
        assert_eq!(word_start_before(text, text.len()), "héllo ".len());
        assert_eq!(word_range_at(text, 0), 0.."héllo".len());
    }
}
