use gpui::rgb;

use super::{Theme, sizes};

/// A calm, off-white light palette at the same contrast bar as [`super::dark`].
pub(super) fn palette() -> Theme {
    let mut theme = sizes::base();
    theme.background = rgb(0xf4f4f2);
    theme.surface = rgb(0xffffff);
    theme.surface_hover = rgb(0xe9e9e6);
    theme.surface_active = rgb(0xdedede);
    theme.border = rgb(0x8a8a8a);
    theme.border_focus = rgb(0x0f6fa3);
    theme.text = rgb(0x1c1c1a);
    theme.text_muted = rgb(0x5a5a57);
    theme.accent = rgb(0x0f6fa3);
    theme.accent_text = rgb(0xffffff);
    theme.selection = rgb(0x9ecbea);
    theme.danger = rgb(0x9c2b22);
    theme.ai_badge_bg = rgb(0xd7eaf7);
    theme.ai_badge_text = rgb(0x0a5a82);
    theme.eq_point_colors = [
        rgb(0x0f6fa3),
        rgb(0xb5650a),
        rgb(0x1f8a4c),
        rgb(0xb52c80),
        rgb(0x8a7a00),
        rgb(0x6c3fc4),
        rgb(0x0a8c75),
        rgb(0x9c2b22),
    ];
    theme
}
