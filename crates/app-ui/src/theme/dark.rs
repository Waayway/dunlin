use gpui::rgb;

use super::{Theme, sizes};

/// Today's look: a near-black shell with a bright cyan-blue accent.
pub(super) fn palette() -> Theme {
    let mut theme = sizes::base();
    theme.background = rgb(0x121212);
    theme.surface = rgb(0x181818);
    theme.surface_hover = rgb(0x242424);
    theme.surface_active = rgb(0x2a2a2a);
    // Brighter than a strictly decorative divider would need, so it clears the
    // 3:1 UI-border contrast bar checked in this module's tests.
    theme.border = rgb(0x686868);
    theme.border_focus = rgb(0x3ba7e0);
    theme.text = rgb(0xf2f2f2);
    theme.text_muted = rgb(0x9a9a9a);
    theme.accent = rgb(0x3ba7e0);
    theme.accent_text = rgb(0x061219);
    theme.selection = rgb(0x1d4f6b);
    theme.danger = rgb(0xe05a4f);
    theme.ai_badge_bg = rgb(0x15314a);
    theme.ai_badge_text = rgb(0x8fd0f5);
    theme.eq_point_colors = [
        rgb(0x3ba7e0),
        rgb(0xe0953b),
        rgb(0x4cc274),
        rgb(0xe05fa8),
        rgb(0xd8cf3f),
        rgb(0xa478e8),
        rgb(0x3be0c4),
        rgb(0xe0594f),
    ];
    theme
}
