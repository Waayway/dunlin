use gpui::Pixels;

use crate::theme::Theme;

/// Where the right-hand Lyrics/Queue panel sits relative to the cover.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelLayout {
    /// Cover on the left, panel to its right — the normal, wide-window shape.
    SideBySide,
    /// Panel under the cover — narrow windows, where there is no room for both side by
    /// side without squeezing either into uselessness.
    Stacked,
}

/// Picks the layout for a window `width`. Reuses `theme.player_bar_breakpoint_medium`
/// (about 1000px) rather than a second, near-identical token: the brief's "below about
/// 1000px" for this view and the player bar's own medium breakpoint are the same line in
/// practice, and a separate token would just be two numbers that have to be kept in step
/// by hand.
pub fn panel_layout(width: Pixels, theme: &Theme) -> PanelLayout {
    if width >= theme.player_bar_breakpoint_medium {
        PanelLayout::SideBySide
    } else {
        PanelLayout::Stacked
    }
}

/// How big the left-hand cover should be: as much of the window's height as there is
/// room for, up to `theme.now_playing_cover_max`, never smaller than a small cover
/// (`theme.small_cover_size` doubled, a sane floor for a view whose whole point is a big
/// cover) even in a very short window.
pub fn cover_size_for(viewport_height: Pixels, theme: &Theme) -> Pixels {
    let floor = theme.small_cover_size * 2.0;
    let available =
        (viewport_height - theme.player_bar_height - theme.now_playing_chrome_reserve).max(floor);
    available.min(theme.now_playing_cover_max)
}

#[cfg(test)]
mod tests {
    use gpui::px;

    use super::*;

    #[test]
    fn narrow_windows_stack_the_panel_under_the_cover() {
        let theme = Theme::dark();
        assert_eq!(panel_layout(px(900.0), &theme), PanelLayout::Stacked);
        assert_eq!(panel_layout(px(999.0), &theme), PanelLayout::Stacked);
    }

    #[test]
    fn wide_windows_put_the_panel_beside_the_cover() {
        let theme = Theme::dark();
        assert_eq!(panel_layout(px(1000.0), &theme), PanelLayout::SideBySide);
        assert_eq!(panel_layout(px(1280.0), &theme), PanelLayout::SideBySide);
        assert_eq!(panel_layout(px(1920.0), &theme), PanelLayout::SideBySide);
        assert_eq!(panel_layout(px(2560.0), &theme), PanelLayout::SideBySide);
    }

    #[test]
    fn the_cover_grows_with_the_window_up_to_the_cap() {
        let theme = Theme::dark();
        let short = cover_size_for(px(700.0), &theme);
        let tall = cover_size_for(px(1200.0), &theme);
        assert!(short < tall);
        assert!(tall <= theme.now_playing_cover_max);
    }

    #[test]
    fn the_cover_never_shrinks_past_the_floor_in_a_very_short_window() {
        let theme = Theme::dark();
        let size = cover_size_for(px(100.0), &theme);
        assert_eq!(size, theme.small_cover_size * 2.0);
    }

    #[test]
    fn the_cover_never_grows_past_the_cap_in_a_very_tall_window() {
        let theme = Theme::dark();
        let size = cover_size_for(px(4000.0), &theme);
        assert_eq!(size, theme.now_playing_cover_max);
    }
}
