use gpui::Hsla;
use gpui::component::ThemeColor;

use super::{Theme, is_dark};

/// The projection [`super::set_theme`] pushes onto the kit, split out so the mapping itself is
/// unit-testable without a live `App`. Starts from the kit's own dark/light preset (for
/// every token we have no equivalent of yet: charts, the sheet/list settings, ...) and
/// overrides the ones our `Theme` does have an opinion on.
pub(super) fn kit_colors(theme: &Theme) -> ThemeColor {
    let mut colors = if is_dark(theme) {
        *ThemeColor::dark()
    } else {
        *ThemeColor::light()
    };
    colors.background = theme.background.into();
    colors.foreground = theme.text.into();
    colors.border = theme.border.into();
    // D-33: the kit's `Input` draws its resting outline from this token, not `border` —
    // left on `surface` (the same colour as the window behind it) the box was all but
    // invisible until focused.
    colors.input = theme.border.into();
    colors.popover = theme.surface.into();
    colors.popover_foreground = theme.text.into();
    colors.muted = theme.surface.into();
    colors.muted_foreground = theme.text_muted.into();
    colors.primary = theme.accent.into();
    colors.primary_hover = theme.accent.into();
    colors.primary_active = theme.accent.into();
    colors.primary_foreground = theme.accent_text.into();
    colors.danger = theme.danger.into();
    colors.danger_hover = theme.danger.into();
    colors.danger_active = theme.danger.into();
    // The kit's `Input` draws its focus border from `ring`, the blinking caret from
    // `caret`, and selected text's background from `selection` — the same three
    // things our own, now-deleted `TextInput` drew from `border_focus`/`accent`/
    // `selection`, so phase 6b's text-input migration maps all three rather than
    // leaving them on the kit's own preset.
    colors.ring = theme.border_focus.into();
    colors.caret = theme.accent.into();
    colors.selection = theme.selection.into();
    // The track stays fully transparent (the kit's own default: a visible bar behind
    // the thumb reads as a stray strip of color on every scroll area, not a scrollbar)
    // while the thumb itself is theme-coloured rather than left on the kit's own grey,
    // so it fades out at idle and reads as part of this theme on hover/drag.
    colors.scrollbar = Hsla::from(theme.text_muted).alpha(0.0);
    colors.scrollbar_thumb = Hsla::from(theme.text_muted).alpha(0.55);
    colors.scrollbar_thumb_hover = Hsla::from(theme.text_muted).alpha(0.85);
    colors
}
