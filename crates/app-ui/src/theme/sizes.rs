use gpui::{Rgba, px, rgb};

use super::Theme;

/// Every size, radius and spacing token: identical between the dark and light palettes,
/// only colour differs between [`super::Theme::dark`] and [`super::Theme::light`]. This
/// is the one place every size literal lives; the colour fields below are a placeholder
/// that [`super::dark::palette`]/[`super::light::palette`] always overwrite before the
/// `Theme` is used, so a value here is never actually read as a colour.
pub(super) fn base() -> Theme {
    let placeholder: Rgba = rgb(0x000000);
    Theme {
        background: placeholder,
        surface: placeholder,
        surface_hover: placeholder,
        surface_active: placeholder,
        border: placeholder,
        border_focus: placeholder,
        text: placeholder,
        text_muted: placeholder,
        accent: placeholder,
        accent_text: placeholder,
        selection: placeholder,
        danger: placeholder,
        scrim: placeholder,
        ai_badge_bg: placeholder,
        ai_badge_text: placeholder,
        eq_point_colors: [placeholder; 8],

        sidebar_width: px(248.0),
        player_bar_height: px(84.0),
        player_bar_seek_row_height: px(20.0),
        player_bar_controls_row_height: px(64.0),
        cover_size: px(160.0),
        row_height: px(56.0),
        list_heading_height: px(28.0),
        radius: px(8.0),
        radius_small: px(4.0),
        radius_md: px(12.0),
        radius_lg: px(16.0),
        gap: px(12.0),
        gap_small: px(8.0),
        padding: px(16.0),
        page_padding: px(24.0),
        row_number_width: px(32.0),
        row_number_extra_char_width: px(10.0),
        small_cover_size: px(32.0),
        field_width: px(360.0),

        palette_width: px(560.0),
        palette_list_height: px(320.0),
        palette_top_gap: px(96.0),

        lyrics_line_gap: px(14.0),
        lyrics_edge_pad: px(260.0),

        icon_size: px(16.0),
        icon_size_large: px(20.0),
        play_button_size: px(40.0),
        icon_button_size: px(32.0),
        row_icon_button_width: px(28.0),
        rail_height: px(4.0),
        rail_height_hover: px(6.0),
        rail_hit_height: px(20.0),
        volume_slider_width: px(80.0),
        volume_slider_width_narrow: px(40.0),
        volume_readout_width: px(58.0),
        eq_graph_height: px(220.0),
        eq_handle_size: px(14.0),
        eq_handle_size_selected: px(18.0),
        eq_field_value_width: px(72.0),
        eq_field_slider_width: px(200.0),
        eq_handle_font_size: px(11.0),
        eq_handle_font_size_small: px(9.0),
        shortcut_chord_width: px(160.0),
        row_favorite_width: px(28.0),
        row_quality_width: px(64.0),
        row_duration_width: px(48.0),

        player_bar_breakpoint_wide: px(1100.0),
        player_bar_breakpoint_medium: px(1000.0),
        player_bar_breakpoint_narrow: px(900.0),

        now_playing_cover_max: px(560.0),
        now_playing_chrome_reserve: px(260.0),
    }
}
