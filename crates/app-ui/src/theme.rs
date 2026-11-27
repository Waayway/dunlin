use gpui::{Global, Pixels, Rgba, px, rgb};

/// Every color and size used by the shell, in one place, so no view hardcodes a value.
#[derive(Debug, Clone, Copy)]
pub struct Theme {
    pub background: Rgba,
    pub surface: Rgba,
    pub surface_hover: Rgba,
    pub surface_active: Rgba,
    pub border: Rgba,
    pub border_focus: Rgba,
    pub text: Rgba,
    pub text_muted: Rgba,
    pub accent: Rgba,
    pub accent_text: Rgba,
    pub danger: Rgba,

    pub sidebar_width: Pixels,
    pub player_bar_height: Pixels,
    pub cover_size: Pixels,
    pub row_height: Pixels,
    pub radius: Pixels,
    pub radius_small: Pixels,
    pub gap: Pixels,
    pub gap_small: Pixels,
    pub padding: Pixels,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            background: rgb(0x121212),
            surface: rgb(0x181818),
            surface_hover: rgb(0x242424),
            surface_active: rgb(0x2a2a2a),
            border: rgb(0x2e2e2e),
            border_focus: rgb(0x3ba7e0),
            text: rgb(0xf2f2f2),
            text_muted: rgb(0x9a9a9a),
            accent: rgb(0x3ba7e0),
            accent_text: rgb(0x061219),
            danger: rgb(0xe05a4f),

            sidebar_width: px(220.0),
            player_bar_height: px(96.0),
            cover_size: px(160.0),
            row_height: px(48.0),
            radius: px(8.0),
            radius_small: px(4.0),
            gap: px(12.0),
            gap_small: px(6.0),
            padding: px(16.0),
        }
    }
}

impl Global for Theme {}
