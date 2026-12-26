use gpui::{rgb, rgba};

use super::{Theme, sizes};

/// Today's look: warm near-black neutrals with the rust accent, from the dunlin's
/// summer back (`docs/design/README.md`'s colour table).
pub(super) fn palette() -> Theme {
    let mut theme = sizes::base();
    theme.background = rgb(0x101214);
    theme.surface = rgb(0x171a1d);
    theme.surface_hover = rgb(0x20252a);
    theme.surface_active = rgb(0x292f35);
    // Brighter than a strictly decorative divider would need, so it clears the
    // 3:1 UI-border contrast bar checked in this module's tests.
    theme.border = rgb(0x6f7479);
    theme.border_focus = rgb(0xe8743b);
    theme.text = rgb(0xf2eee7);
    theme.text_muted = rgb(0xa8a296);
    theme.accent = rgb(0xe8743b);
    theme.accent_text = rgb(0x1b0d05);
    theme.selection = rgb(0x5b2d17);
    theme.danger = rgb(0xf0627a);
    // 60% black, the same on both palettes: a dialog dims whatever is behind it rather
    // than reading as part of either theme.
    theme.scrim = rgba(0x00000099);
    theme.ai_badge_bg = rgb(0x17313b);
    theme.ai_badge_text = rgb(0x6bb7d1);
    // Point 1 is the new rust accent (it used to be the old cyan-blue accent); the
    // other seven are reordered, not just left in place, so no two array-adjacent
    // points (drawn next to each other on the graph, in frequency order) land on
    // hues close enough to confuse — see `theme::tests::eq_point_colors_stay_apart`.
    theme.eq_point_colors = [
        rgb(0xe8743b), // 1: accent (rust)
        rgb(0x3be0c4), // 2: teal
        rgb(0xe0953b), // 3: orange
        rgb(0xa478e8), // 4: purple
        rgb(0xd8cf3f), // 5: yellow
        rgb(0xe05fa8), // 6: pink
        rgb(0xe0594f), // 7: red
        rgb(0x4cc274), // 8: green
    ];
    theme
}
