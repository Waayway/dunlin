use gpui::{
    App, Bounds, Context, ElementInputHandler, Entity, FocusHandle, IntoElement, MouseButton,
    Pixels, Render, ShapedLine, Styled, TextAlign, TextRun, Window, canvas, div, fill, point,
    prelude::*, px, size,
};
use unicode_segmentation::UnicodeSegmentation;

use crate::theme::Theme;

use super::{LastLayout, MASK_GLYPH, TextAction, TextInput, action_for};

/// How wide the caret is painted.
const CARET_WIDTH: Pixels = px(1.5);

/// How much of the box is kept visible past the caret when scrolling to follow it.
const SCROLL_MARGIN: Pixels = px(12.0);

impl Render for TextInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let focused = self.focus.is_focused(window);
        let entity = cx.entity();
        let height = line_height(window);

        div()
            .id(self.element_id.clone())
            .track_focus(&self.focus)
            .key_context("TextInput")
            .w_full()
            .px(theme.gap_small)
            .py(theme.gap_small)
            .rounded(theme.radius_small)
            .bg(theme.surface)
            .border_1()
            .border_color(if focused {
                theme.border_focus
            } else {
                theme.border
            })
            .cursor_text()
            .overflow_hidden()
            .on_key_down(
                cx.listener(|this, event: &gpui::KeyDownEvent, _window, cx| {
                    let consumed = !matches!(action_for(&event.keystroke), TextAction::Ignored);
                    this.handle_key(event, cx);
                    // Keystrokes the box consumed must not also drive the shell's shortcuts;
                    // the ones it ignored (Ctrl+Q, Ctrl+F, Ctrl+,) are deliberately not
                    // stopped, so they still reach `AppShell`.
                    if consumed {
                        cx.stop_propagation();
                    }
                }),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event, window, cx| {
                    cx.stop_propagation();
                    this.handle_mouse_down(event, window, cx);
                }),
            )
            .on_mouse_move(cx.listener(|this, event, _window, cx| {
                this.handle_mouse_move(event, cx);
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _event, _window, cx| {
                    this.handle_mouse_up(cx);
                }),
            )
            .child(
                // One canvas rather than a custom `Element`: all this needs from the
                // low-level API is a shaped line plus a few quads, and the canvas gives
                // exactly that (it is also how gpui's own tests install an
                // `ElementInputHandler`).
                canvas(
                    move |bounds, window, cx| {
                        entity.update(cx, |input, cx| input.prepaint(bounds, window, cx))
                    },
                    paint,
                )
                .w_full()
                .h(height),
            )
    }
}

fn line_height(window: &Window) -> Pixels {
    window.text_style().line_height_in_pixels(window.rem_size())
}

/// Everything paint needs, measured once the bounds are known.
pub(super) struct Prepaint {
    line: ShapedLine,
    placeholder: Option<ShapedLine>,
    line_height: Pixels,
    scroll_x: Pixels,
    caret_x: Pixels,
    /// Start and end x of the selection highlight, in text-local coordinates.
    selection: Option<(Pixels, Pixels)>,
    /// Start and end x of the IME's pre-edit underline.
    marked: Option<(Pixels, Pixels)>,
    focused: bool,
    focus: FocusHandle,
    /// The entity the platform input handler is pointed at while this box has the focus.
    entity: Entity<TextInput>,
    theme: Theme,
}

impl TextInput {
    fn prepaint(
        &mut self,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Prepaint {
        let theme = *cx.global::<Theme>();
        let focused = self.focus.is_focused(window);
        let style = window.text_style();
        let font_size = style.font_size.to_pixels(window.rem_size());
        let line_height = style.line_height_in_pixels(window.rem_size());

        let display = self.display_text();
        let run = TextRun {
            len: display.len(),
            font: style.font(),
            color: theme.text.into(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let line = window
            .text_system()
            .shape_line(display.clone().into(), font_size, &[run], None);

        let caret_x = line.x_for_index(self.display_index_for(self.buffer.caret()));
        self.scroll_x = follow_caret(self.scroll_x, caret_x, bounds.size.width);

        let range = self.buffer.selection();
        let selection = (!range.is_empty()).then(|| {
            (
                line.x_for_index(self.display_index_for(range.start)),
                line.x_for_index(self.display_index_for(range.end)),
            )
        });
        let marked = self.marked.clone().map(|range| {
            (
                line.x_for_index(self.display_index_for(range.start)),
                line.x_for_index(self.display_index_for(range.end)),
            )
        });

        self.last_layout = Some(LastLayout {
            text_origin_x: bounds.origin.x - self.scroll_x,
            boundaries: self.boundaries(&line),
            width: line.width(),
        });

        let placeholder = (display.is_empty() && !self.placeholder.is_empty()).then(|| {
            let run = TextRun {
                len: self.placeholder.len(),
                font: style.font(),
                color: theme.text_muted.into(),
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            window
                .text_system()
                .shape_line(self.placeholder.clone(), font_size, &[run], None)
        });

        Prepaint {
            line,
            placeholder,
            line_height,
            scroll_x: self.scroll_x,
            caret_x,
            selection,
            marked,
            focused,
            focus: self.focus.clone(),
            entity: cx.entity(),
            theme,
        }
    }

    /// The offset in the *displayed* string for an offset in the value. They differ only
    /// when the box is masked, where one char of the value is one mask glyph.
    fn display_index_for(&self, value_index: usize) -> usize {
        let value = self.buffer.text();
        let value_index = value_index.min(value.len());
        if !self.masked {
            return value_index;
        }
        value[..value_index].chars().count() * MASK_GLYPH.len_utf8()
    }

    /// Every grapheme boundary's x offset, paired with the offset *in the value* a click
    /// there moves the caret to — so hit-testing a masked box still lands in the right
    /// place in the real text.
    fn boundaries(&self, line: &ShapedLine) -> Vec<(Pixels, usize)> {
        let value = self.buffer.text();
        let mut boundaries = vec![(line.x_for_index(0), 0)];
        if self.masked {
            let mut display_offset = 0;
            for (offset, ch) in value.char_indices() {
                display_offset += MASK_GLYPH.len_utf8();
                boundaries.push((line.x_for_index(display_offset), offset + ch.len_utf8()));
            }
        } else {
            for (offset, grapheme) in value.grapheme_indices(true) {
                let end = offset + grapheme.len();
                boundaries.push((line.x_for_index(end), end));
            }
        }
        boundaries
    }
}

/// Keeps the caret inside the visible part of the box by nudging the scroll offset —
/// never more than it has to, so typing in the middle of a long value does not jump.
fn follow_caret(scroll_x: Pixels, caret_x: Pixels, width: Pixels) -> Pixels {
    if caret_x > scroll_x + width - SCROLL_MARGIN {
        return (caret_x - width + SCROLL_MARGIN).max(px(0.0));
    }
    if caret_x < scroll_x {
        return caret_x.max(px(0.0));
    }
    scroll_x
}

fn paint(bounds: Bounds<Pixels>, prepaint: Prepaint, window: &mut Window, cx: &mut App) {
    let theme = prepaint.theme;
    let origin = point(bounds.origin.x - prepaint.scroll_x, bounds.origin.y);

    if let Some((start, end)) = prepaint.selection {
        // The same fill a selected row uses, so a selection reads as "selected" rather
        // than as a second caret.
        window.paint_quad(fill(
            Bounds::new(
                point(origin.x + start, bounds.origin.y),
                size(end - start, prepaint.line_height),
            ),
            theme.surface_active,
        ));
    }

    if let Some(placeholder) = prepaint.placeholder {
        let _ = placeholder.paint(
            bounds.origin,
            prepaint.line_height,
            TextAlign::Left,
            None,
            window,
            cx,
        );
    }
    let _ = prepaint.line.paint(
        origin,
        prepaint.line_height,
        TextAlign::Left,
        None,
        window,
        cx,
    );

    // The IME's pre-edit run, underlined: the convention every platform input method
    // expects, and the only way to tell composing text from committed text.
    if let Some((start, end)) = prepaint.marked {
        window.paint_quad(fill(
            Bounds::new(
                point(
                    origin.x + start,
                    bounds.origin.y + prepaint.line_height - px(1.0),
                ),
                size(end - start, px(1.0)),
            ),
            theme.accent,
        ));
    }

    if prepaint.focused {
        window.paint_quad(fill(
            Bounds::new(
                point(origin.x + prepaint.caret_x, bounds.origin.y),
                size(CARET_WIDTH, prepaint.line_height),
            ),
            theme.accent,
        ));
        // Only a focused box claims the platform input handler, so the IME is never
        // pointed at a box the user is not typing into.
        window.handle_input(
            &prepaint.focus,
            ElementInputHandler::new(bounds, prepaint.entity),
            cx,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scroll_follows_the_caret_off_the_right_edge() {
        let width = px(100.0);
        // Caret inside the visible window: no scroll.
        assert_eq!(follow_caret(px(0.0), px(50.0), width), px(0.0));
        // Caret past the right edge: scrolled just enough to show it plus the margin.
        assert_eq!(follow_caret(px(0.0), px(140.0), width), px(52.0));
    }

    #[test]
    fn the_scroll_follows_the_caret_off_the_left_edge() {
        assert_eq!(follow_caret(px(50.0), px(20.0), px(100.0)), px(20.0));
        // And never goes negative.
        assert_eq!(follow_caret(px(50.0), px(-10.0), px(100.0)), px(0.0));
    }
}
