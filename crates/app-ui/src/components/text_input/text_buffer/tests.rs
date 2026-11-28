use super::*;

/// "e" + combining acute: one grapheme, three bytes.
const E_ACUTE: &str = "e\u{301}";
/// A ZWJ family emoji: one grapheme, eleven bytes.
const FAMILY: &str = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";

fn buffer(text: &str) -> TextBuffer {
    TextBuffer::new(text)
}

#[test]
fn a_new_buffer_has_the_caret_at_the_end_and_no_selection() {
    let buffer = buffer("abc");
    assert_eq!(buffer.text(), "abc");
    assert_eq!(buffer.caret(), 3);
    assert!(!buffer.has_selection());
    assert_eq!(buffer.selected_text(), "");
    assert!(buffer.copy().is_none());
}

#[test]
fn typing_inserts_at_the_caret() {
    let mut buffer = buffer("ac");
    buffer.move_to(1, false);
    buffer.insert("b");
    assert_eq!(buffer.text(), "abc");
    assert_eq!(buffer.caret(), 2);
}

#[test]
fn typing_over_a_selection_replaces_it() {
    let mut buffer = buffer("hello world");
    buffer.select_range(0..5);
    buffer.insert("goodbye");
    assert_eq!(buffer.text(), "goodbye world");
    assert_eq!(buffer.caret(), 7);
    assert!(!buffer.has_selection());
}

#[test]
fn pasted_control_characters_are_dropped() {
    let mut buffer = TextBuffer::default();
    buffer.insert(" https://tidal.com/x\r\n\tmore ");
    assert_eq!(buffer.text(), " https://tidal.com/xmore ");
}

#[test]
fn backspace_deletes_one_grapheme_not_one_byte() {
    let mut buffer = buffer(&format!("a{E_ACUTE}"));
    buffer.delete_backward();
    assert_eq!(buffer.text(), "a");
    buffer.delete_backward();
    assert_eq!(buffer.text(), "");
    // And on an empty buffer it is simply a no-op.
    buffer.delete_backward();
    assert_eq!(buffer.text(), "");
    assert_eq!(buffer.caret(), 0);
}

#[test]
fn backspace_over_an_emoji_sequence_removes_the_whole_sequence() {
    let mut buffer = buffer(&format!("hi{FAMILY}"));
    buffer.delete_backward();
    assert_eq!(buffer.text(), "hi");
}

#[test]
fn backspace_with_a_selection_deletes_exactly_the_selection() {
    let mut buffer = buffer("hello world");
    buffer.select_range(5..11);
    buffer.delete_backward();
    assert_eq!(buffer.text(), "hello");
    assert_eq!(buffer.caret(), 5);
}

#[test]
fn delete_forward_removes_the_grapheme_after_the_caret() {
    let mut buffer = buffer(&format!("{E_ACUTE}b"));
    buffer.move_home(false);
    buffer.delete_forward();
    assert_eq!(buffer.text(), "b");
    assert_eq!(buffer.caret(), 0);
    buffer.delete_forward();
    assert_eq!(buffer.text(), "");
    // At the end it is a no-op.
    buffer.delete_forward();
    assert_eq!(buffer.text(), "");
}

#[test]
fn ctrl_backspace_deletes_the_word_behind_the_caret() {
    let mut buffer = buffer("hello world again");
    buffer.delete_word_backward();
    assert_eq!(buffer.text(), "hello world ");
    buffer.delete_word_backward();
    assert_eq!(buffer.text(), "hello ");
}

#[test]
fn ctrl_delete_deletes_the_word_ahead_of_the_caret() {
    let mut buffer = buffer("hello world");
    buffer.move_home(false);
    buffer.delete_word_forward();
    assert_eq!(buffer.text(), " world");
    assert_eq!(buffer.caret(), 0);
}

#[test]
fn a_word_delete_with_a_selection_deletes_only_the_selection() {
    let mut buffer = buffer("hello world");
    buffer.select_range(0..2);
    buffer.delete_word_backward();
    assert_eq!(buffer.text(), "llo world");
    buffer.select_range(0..2);
    buffer.delete_word_forward();
    assert_eq!(buffer.text(), "o world");
}

#[test]
fn arrows_step_by_grapheme_and_saturate() {
    let mut buffer = buffer(&format!("a{E_ACUTE}"));
    assert_eq!(buffer.caret(), 4);
    buffer.move_left(false);
    assert_eq!(buffer.caret(), 1);
    buffer.move_left(false);
    assert_eq!(buffer.caret(), 0);
    buffer.move_left(false);
    assert_eq!(buffer.caret(), 0);
    buffer.move_right(false);
    assert_eq!(buffer.caret(), 1);
    buffer.move_right(false);
    assert_eq!(buffer.caret(), 4);
    buffer.move_right(false);
    assert_eq!(buffer.caret(), 4);
}

#[test]
fn an_unshifted_arrow_collapses_a_selection_to_its_near_end() {
    let mut buffer = buffer("hello world");
    buffer.select_range(2..7);
    buffer.move_left(false);
    assert_eq!(buffer.caret(), 2);
    assert!(!buffer.has_selection());

    buffer.select_range(2..7);
    buffer.move_right(false);
    assert_eq!(buffer.caret(), 7);
    assert!(!buffer.has_selection());
}

#[test]
fn shift_arrows_grow_and_shrink_the_selection() {
    let mut buffer = buffer("abcdef");
    buffer.move_home(false);
    buffer.move_right(true);
    buffer.move_right(true);
    assert_eq!(buffer.selected_text(), "ab");
    buffer.move_left(true);
    assert_eq!(buffer.selected_text(), "a");
    // Shift+Left past the anchor selects backwards.
    buffer.move_left(true);
    buffer.move_left(true);
    assert_eq!(buffer.selected_text(), "");
    assert_eq!(buffer.caret(), 0);
}

#[test]
fn home_and_end_jump_to_the_ends() {
    let mut buffer = buffer("abcdef");
    buffer.move_home(false);
    assert_eq!(buffer.caret(), 0);
    buffer.move_end(false);
    assert_eq!(buffer.caret(), 6);
    buffer.move_home(true);
    assert_eq!(buffer.selected_text(), "abcdef");
}

#[test]
fn ctrl_arrows_move_by_word() {
    let mut buffer = buffer("hello  world");
    buffer.move_word_left(false);
    assert_eq!(buffer.caret(), 7);
    buffer.move_word_left(false);
    assert_eq!(buffer.caret(), 0);
    buffer.move_word_right(false);
    assert_eq!(buffer.caret(), 5);
    buffer.move_word_right(false);
    assert_eq!(buffer.caret(), 12);
}

#[test]
fn ctrl_shift_arrows_select_by_word() {
    let mut buffer = buffer("hello world");
    buffer.move_home(false);
    buffer.move_word_right(true);
    assert_eq!(buffer.selected_text(), "hello");
}

#[test]
fn select_all_covers_everything() {
    let mut buffer = buffer("hello");
    buffer.select_all();
    assert_eq!(buffer.selected_text(), "hello");
    assert_eq!(buffer.selection(), 0..5);
}

#[test]
fn double_click_selects_a_word() {
    let mut buffer = buffer("hello world");
    buffer.select_word_at(7);
    assert_eq!(buffer.selected_text(), "world");
}

#[test]
fn clicking_inside_a_grapheme_lands_on_its_boundary() {
    let mut buffer = buffer(&format!("{E_ACUTE}x"));
    // Byte 1 and 2 are inside the combining cluster.
    buffer.move_to(1, false);
    assert_eq!(buffer.caret(), 0);
    buffer.move_to(2, false);
    assert_eq!(buffer.caret(), 0);
    buffer.move_to(3, false);
    assert_eq!(buffer.caret(), 3);
    // Past the end clamps to the end rather than panicking.
    buffer.move_to(999, false);
    assert_eq!(buffer.caret(), buffer.text().len());
}

#[test]
fn dragging_selects_from_where_the_press_landed() {
    let mut buffer = buffer("hello world");
    buffer.move_to(0, false);
    buffer.move_to(5, true);
    assert_eq!(buffer.selected_text(), "hello");
    // Dragging back past the anchor selects the other way.
    buffer.move_to(0, true);
    assert!(!buffer.has_selection());
}

#[test]
fn cut_takes_the_selection_and_copy_leaves_it() {
    let mut buffer = buffer("hello world");
    buffer.select_range(0..5);
    assert_eq!(buffer.copy().as_deref(), Some("hello"));
    assert_eq!(buffer.text(), "hello world");
    assert_eq!(buffer.cut().as_deref(), Some("hello"));
    assert_eq!(buffer.text(), " world");
    // Nothing selected: the clipboard is left alone.
    assert!(buffer.cut().is_none());
    assert_eq!(buffer.text(), " world");
}

#[test]
fn an_ime_replacement_range_is_clamped_instead_of_panicking() {
    // An end inside the combining cluster, and a start past the text.
    let mut inside = buffer(&format!("a{E_ACUTE}b"));
    inside.replace_range(1..2, "Z");
    assert_eq!(inside.text(), format!("aZ{E_ACUTE}b"));

    let mut past_the_end = buffer("abc");
    past_the_end.replace_range(99..200, "!");
    assert_eq!(past_the_end.text(), "abc!");

    // A reversed range is treated as empty at its start, not as a panic.
    let mut reversed = buffer("abc");
    reversed.replace_range(std::ops::Range { start: 2, end: 1 }, "X");
    assert_eq!(reversed.text(), "abXc");
}

#[test]
fn an_ime_composition_replaces_what_it_marked() {
    // What a Japanese IME does: mark "ni", then commit the kanji over it.
    let mut buffer = TextBuffer::default();
    buffer.insert("ni");
    let marked = 0..buffer.text().len();
    buffer.replace_range(marked, "\u{4E8C}");
    assert_eq!(buffer.text(), "\u{4E8C}");
    assert_eq!(buffer.caret(), buffer.text().len());
}

#[test]
fn set_text_and_clear_reset_the_selection() {
    let mut buffer = buffer("hello");
    buffer.select_all();
    buffer.set_text("new value");
    assert!(!buffer.has_selection());
    assert_eq!(buffer.caret(), 9);
    buffer.clear();
    assert!(buffer.is_empty());
    assert_eq!(buffer.caret(), 0);
}

#[test]
fn editing_is_consistent_over_a_mixed_script_string() {
    // Latin, combining, CJK and an emoji in one value: every step stays on a boundary
    // and the text stays valid UTF-8 (which a byte-wise edit would not guarantee).
    let mut buffer = buffer(&format!("a{E_ACUTE}\u{4E8C}{FAMILY}z"));
    let original = buffer.text().to_string();
    let mut steps = 0;
    while buffer.caret() > 0 {
        buffer.move_left(false);
        steps += 1;
        assert!(buffer.text().is_char_boundary(buffer.caret()));
    }
    assert_eq!(steps, 5, "five graphemes, five cursor steps");
    assert_eq!(buffer.text(), original);

    for _ in 0..5 {
        buffer.delete_forward();
    }
    assert!(buffer.is_empty());
}
