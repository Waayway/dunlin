use gpui::{rgb, rgba};

use super::{Theme, sizes};

/// A calm, off-white light palette at the same contrast bar as [`super::dark`], from
/// the dunlin's winter front (`docs/design/README.md`'s colour table). The accent here
/// (`#a23d10`) is deliberately darker than the dark palette's `#e8743b` — and darker
/// still than this phase's first pass, `#b24212`, the owner's "the first light accent
/// failed that" correction: `#b24212` reached 4.5:1 as text on `surface_hover` but only
/// 4.13:1 on `surface_active` (the selected row), a pair the README's own contrast
/// paragraph never named. `#a23d10` is the darkest rust that clears 4.5:1 on both.
pub(super) fn palette() -> Theme {
    let mut theme = sizes::base();
    theme.background = rgb(0xf6f3ed);
    theme.surface = rgb(0xffffff);
    theme.surface_hover = rgb(0xece8df);
    theme.surface_active = rgb(0xe0dbcf);
    theme.border = rgb(0x85807a);
    theme.border_focus = rgb(0xa23d10);
    theme.text = rgb(0x1d1a16);
    theme.text_muted = rgb(0x5c574e);
    theme.accent = rgb(0xa23d10);
    theme.accent_text = rgb(0xffffff);
    theme.selection = rgb(0xf1c7ad);
    theme.danger = rgb(0xb3261e);
    // Same as `dark::palette`'s scrim — see its comment.
    theme.scrim = rgba(0x00000099);
    theme.ai_badge_bg = rgb(0xd6e9f0);
    theme.ai_badge_text = rgb(0x1e6a84);
    // Same reordering as `dark::palette`'s `eq_point_colors` — see its comment.
    theme.eq_point_colors = [
        rgb(0xa23d10), // 1: accent (rust)
        rgb(0x0a8c75), // 2: teal
        rgb(0xb5650a), // 3: orange
        rgb(0x6c3fc4), // 4: purple
        rgb(0x8a7a00), // 5: yellow
        rgb(0xb52c80), // 6: pink
        rgb(0x9c2b22), // 7: red
        rgb(0x1f8a4c), // 8: green
    ];
    theme
}
