use app_settings::ThemeChoice;
use gpui::component::{Theme as KitTheme, ThemeColor, ThemeMode};
use gpui::{App, Global, Hsla, Pixels, Rgba, WindowAppearance, px, rgb};

/// Every color and size used by the shell, in one place, so no view hardcodes a value.
/// Two palettes (`dark`/`light`) share the same token names and sizes; only the colors
/// differ, picked by `Theme::for_appearance` from the system's `WindowAppearance`.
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
    /// Behind selected text in a `TextInput`. Darker/lighter than `accent` so the text
    /// on top of it stays readable — a selection must not look like a filled button.
    pub selection: Rgba,
    pub danger: Rgba,
    /// The "AI" badge pill: accent-tinted, so it reads as a distinct label from the
    /// neutral grey "E" explicit badge rather than a second copy of it.
    pub ai_badge_bg: Rgba,
    pub ai_badge_text: Rgba,

    pub sidebar_width: Pixels,
    /// The player bar's total height: `player_bar_seek_row_height` +
    /// `player_bar_controls_row_height`. Kept as its own token (rather than summed at
    /// each call site) since `context_menu.rs` needs it too, to keep a popup clear of
    /// the bar.
    pub player_bar_height: Pixels,
    /// Row 1: the full-width seek bar and its elapsed/remaining labels.
    pub player_bar_seek_row_height: Pixels,
    /// Row 2: the three-zone now-playing / transport / secondary-controls row.
    pub player_bar_controls_row_height: Pixels,
    pub cover_size: Pixels,
    pub row_height: Pixels,
    /// A virtualized list's section-heading slot (the queue's "Now playing"/"Next in
    /// queue"/"Next from…" labels): one text line plus a little breathing room, fixed
    /// because the virtual list needs every item's height up front.
    pub list_heading_height: Pixels,
    pub radius: Pixels,
    pub radius_small: Pixels,
    pub gap: Pixels,
    pub gap_small: Pixels,
    pub padding: Pixels,
    /// A track row's leading number column at its minimum, 3 characters, right-aligned.
    /// A list whose numbers are longer (see `components::track_row::number_chars`) grows
    /// the column by [`Self::row_number_extra_char_width`] per extra character, so a
    /// 12,000-track list fits as well as a 12-track one, and every row of one list shares
    /// one width so titles still line up.
    pub row_number_width: Pixels,
    pub row_number_extra_char_width: Pixels,
    /// Small square covers: sidebar playlist entries and "Add to playlist" submenu rows.
    pub small_cover_size: Pixels,
    /// How wide a one-line text field on a settings card is. A token is longer than
    /// this, which is fine: the box scrolls with the caret. Full width would make the
    /// card read as a form.
    pub field_width: Pixels,

    /// How wide the command palette overlay is, and how tall its list may grow before it
    /// scrolls: wide enough for a track title and its artist on one line, short enough to
    /// leave the page it is over visible around it.
    pub palette_width: Pixels,
    pub palette_list_height: Pixels,
    /// How far below the top of the window the palette hangs, so the page behind it is
    /// still recognisable.
    pub palette_top_gap: Pixels,

    /// Lyrics are read from across a room, so they get their own, much larger type size
    /// and a matching line gap rather than the body size every other page uses.
    pub lyrics_text: Pixels,
    pub lyrics_line_gap: Pixels,
    /// Blank space above the first and below the last lyric line, so either can still be
    /// scrolled to the middle of the view.
    pub lyrics_edge_pad: Pixels,

    /// An ordinary vector icon (shuffle, repeat, heart, lyrics, queue, mic, volume).
    pub icon_size: Pixels,
    /// The glyph inside the large play/pause button, bigger than an ordinary icon
    /// since the button itself is the centre of the bar.
    pub icon_size_large: Pixels,
    /// The play/pause button: the largest, filled-circle control in the transport zone.
    pub play_button_size: Pixels,
    /// Prev/next, shuffle/repeat and the secondary icon buttons' circular hit area.
    pub icon_button_size: Pixels,
    /// A trailing row control's fixed slot (track row menu button, queue move/remove
    /// buttons) so its icon's own width never shifts a neighbouring column.
    pub row_icon_button_width: Pixels,
    /// The seek/volume rail's resting thickness; `*_hover` on pointer-over.
    pub rail_height: Pixels,
    pub rail_height_hover: Pixels,
    pub volume_slider_width: Pixels,
    /// Narrowed at the bar's lowest responsive tier (see `player_bar`'s width checks).
    pub volume_slider_width_narrow: Pixels,
    /// The dB readout next to the volume slider: wide enough for its longest value
    /// ("-59 dB"), right-aligned, so the number changing never shifts the controls
    /// either side of it.
    pub volume_readout_width: Pixels,
    /// The equalizer graph's height; it is otherwise as wide as the settings card.
    pub eq_graph_height: Pixels,
    /// One point's round handle: its diameter at rest.
    pub eq_handle_size: Pixels,
    /// The selected point's handle, a little larger so it reads as "this one" even
    /// before its border and number are read.
    pub eq_handle_size_selected: Pixels,
    /// The equalizer's per-field readout ("1.2 kHz", "+6.0 dB", "1.41"), beside its
    /// slider, fixed-width so the slider's own length never shifts as the digits do.
    pub eq_field_value_width: Pixels,
    /// The width of each of the point panel's frequency/gain/Q sliders.
    pub eq_field_slider_width: Pixels,
    /// A handle's point number, one or two digits ("1", "11"). The two-digit font is
    /// smaller so 11/12 still fit inside the same circle a single digit does.
    pub eq_handle_font_size: Pixels,
    pub eq_handle_font_size_small: Pixels,
    /// A colour per point, cycled by index — enough distinct hues that two adjacent
    /// points are never confused, cycling back round past 8.
    pub eq_point_colors: [Rgba; 8],
    /// The Keyboard section's chord column ("Ctrl+Shift+N", "Press the keys…"): fixed,
    /// so the Change/Clear/Reset buttons line up down the list instead of stepping with
    /// each chord's own width.
    pub shortcut_chord_width: Pixels,
    /// A track row's heart column: fixed so neither the heart nor the quality pill
    /// after it drifts with whichever row happens to render first.
    pub row_favorite_width: Pixels,
    /// Wide enough for the longest quality label ("HI-RES"), centred, so the pill's
    /// left edge lines up across every row regardless of its own label's width.
    pub row_quality_width: Pixels,
    /// Right-aligned, tabular-figure duration column.
    pub row_duration_width: Pixels,

    /// The player bar's three responsive breakpoints (window width), in the order the
    /// bar gives things up as the window narrows: the quality pill first, then the
    /// queue button's count badge, then the volume slider shrinks. All three are given
    /// up by `player_bar_breakpoint_narrow`, the 900px floor the brief tests at.
    ///
    /// `player_bar_breakpoint_medium` doubles as the Now Playing view's own side-by-side
    /// vs. stacked breakpoint (`pages::now_playing::layout`) — both are "about 1000px",
    /// so this is one token, not two that would have to be kept in step by hand.
    pub player_bar_breakpoint_wide: Pixels,
    pub player_bar_breakpoint_medium: Pixels,
    pub player_bar_breakpoint_narrow: Pixels,

    /// The Now Playing view's left-hand cover: as big as the window's height allows,
    /// up to this.
    pub now_playing_cover_max: Pixels,
    /// Reserved above/below the cover for the view's own chrome (the header's
    /// collapse/fullscreen buttons, the title/artist/album/quality/heart block, the
    /// gaps between them) when picking how big the cover itself can be.
    pub now_playing_chrome_reserve: Pixels,
}

impl Theme {
    /// Today's look: a near-black shell with a bright cyan-blue accent.
    pub fn dark() -> Self {
        Self {
            background: rgb(0x121212),
            surface: rgb(0x181818),
            surface_hover: rgb(0x242424),
            surface_active: rgb(0x2a2a2a),
            // Brighter than a strictly decorative divider would need, so it clears the
            // 3:1 UI-border contrast bar checked in this module's tests.
            border: rgb(0x686868),
            border_focus: rgb(0x3ba7e0),
            text: rgb(0xf2f2f2),
            text_muted: rgb(0x9a9a9a),
            accent: rgb(0x3ba7e0),
            accent_text: rgb(0x061219),
            selection: rgb(0x1d4f6b),
            danger: rgb(0xe05a4f),
            ai_badge_bg: rgb(0x15314a),
            ai_badge_text: rgb(0x8fd0f5),

            sidebar_width: px(220.0),
            player_bar_height: px(84.0),
            player_bar_seek_row_height: px(20.0),
            player_bar_controls_row_height: px(64.0),
            cover_size: px(160.0),
            row_height: px(48.0),
            list_heading_height: px(28.0),
            radius: px(8.0),
            radius_small: px(4.0),
            gap: px(12.0),
            gap_small: px(6.0),
            padding: px(16.0),
            row_number_width: px(32.0),
            row_number_extra_char_width: px(10.0),
            small_cover_size: px(28.0),
            field_width: px(360.0),

            palette_width: px(560.0),
            palette_list_height: px(320.0),
            palette_top_gap: px(96.0),

            lyrics_text: px(24.0),
            lyrics_line_gap: px(14.0),
            lyrics_edge_pad: px(260.0),

            icon_size: px(16.0),
            icon_size_large: px(20.0),
            play_button_size: px(40.0),
            icon_button_size: px(32.0),
            row_icon_button_width: px(28.0),
            rail_height: px(4.0),
            rail_height_hover: px(6.0),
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
            eq_point_colors: [
                rgb(0x3ba7e0),
                rgb(0xe0953b),
                rgb(0x4cc274),
                rgb(0xe05fa8),
                rgb(0xd8cf3f),
                rgb(0xa478e8),
                rgb(0x3be0c4),
                rgb(0xe0594f),
            ],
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

    /// A calm, off-white light palette at the same contrast bar as `dark`.
    pub fn light() -> Self {
        Self {
            background: rgb(0xf4f4f2),
            surface: rgb(0xffffff),
            surface_hover: rgb(0xe9e9e6),
            surface_active: rgb(0xdedede),
            border: rgb(0x8a8a8a),
            border_focus: rgb(0x0f6fa3),
            text: rgb(0x1c1c1a),
            text_muted: rgb(0x5a5a57),
            accent: rgb(0x0f6fa3),
            accent_text: rgb(0xffffff),
            selection: rgb(0x9ecbea),
            danger: rgb(0x9c2b22),
            ai_badge_bg: rgb(0xd7eaf7),
            ai_badge_text: rgb(0x0a5a82),

            sidebar_width: px(220.0),
            player_bar_height: px(84.0),
            player_bar_seek_row_height: px(20.0),
            player_bar_controls_row_height: px(64.0),
            cover_size: px(160.0),
            row_height: px(48.0),
            list_heading_height: px(28.0),
            radius: px(8.0),
            radius_small: px(4.0),
            gap: px(12.0),
            gap_small: px(6.0),
            padding: px(16.0),
            row_number_width: px(32.0),
            row_number_extra_char_width: px(10.0),
            small_cover_size: px(28.0),
            field_width: px(360.0),

            palette_width: px(560.0),
            palette_list_height: px(320.0),
            palette_top_gap: px(96.0),

            lyrics_text: px(24.0),
            lyrics_line_gap: px(14.0),
            lyrics_edge_pad: px(260.0),

            icon_size: px(16.0),
            icon_size_large: px(20.0),
            play_button_size: px(40.0),
            icon_button_size: px(32.0),
            row_icon_button_width: px(28.0),
            rail_height: px(4.0),
            rail_height_hover: px(6.0),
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
            eq_point_colors: [
                rgb(0x0f6fa3),
                rgb(0xb5650a),
                rgb(0x1f8a4c),
                rgb(0xb52c80),
                rgb(0x8a7a00),
                rgb(0x6c3fc4),
                rgb(0x0a8c75),
                rgb(0x9c2b22),
            ],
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

    /// Picks the palette matching the system's reported window appearance.
    pub fn for_appearance(appearance: WindowAppearance) -> Self {
        match appearance {
            WindowAppearance::Light | WindowAppearance::VibrantLight => Self::light(),
            WindowAppearance::Dark | WindowAppearance::VibrantDark => Self::dark(),
        }
    }

    /// The palette for a persisted [`ThemeChoice`], falling back to `system_appearance`
    /// when the user has not overridden it. The settings page goes through here, so
    /// "follow the system" keeps working after an override has been set and cleared.
    pub fn for_choice(choice: ThemeChoice, system_appearance: WindowAppearance) -> Self {
        match choice {
            ThemeChoice::System => Self::for_appearance(system_appearance),
            ThemeChoice::Light => Self::light(),
            ThemeChoice::Dark => Self::dark(),
        }
    }
}

impl Default for Theme {
    fn default() -> Self {
        Self::dark()
    }
}

impl Global for Theme {}

/// Sets `theme` as our global, and pushes the same tokens onto gpui-kit's global
/// theme first. Our `Theme` stays the single source of truth — system-follow
/// (`main`'s `observe_window_appearance`) and the settings override
/// (`AppShell::apply_settings`) both produce a `Theme` and must call this, not
/// `cx.set_global` directly, or the kit's palette would drift from ours the next time
/// either changes it.
pub fn set_theme(cx: &mut App, theme: Theme) {
    let mode = if is_dark(&theme) {
        ThemeMode::Dark
    } else {
        ThemeMode::Light
    };
    KitTheme::change(mode, None, cx);
    let colors = kit_colors(&theme);
    KitTheme::update(cx, |kit| kit.colors = colors);
    cx.set_global(theme);
}

/// The projection [`set_theme`] pushes onto the kit, split out so the mapping itself is
/// unit-testable without a live `App`. Starts from the kit's own dark/light preset (for
/// every token we have no equivalent of yet: charts, the sheet/list settings, ...) and
/// overrides the ones our `Theme` does have an opinion on.
fn kit_colors(theme: &Theme) -> ThemeColor {
    let mut colors = if is_dark(theme) {
        *ThemeColor::dark()
    } else {
        *ThemeColor::light()
    };
    colors.background = theme.background.into();
    colors.foreground = theme.text.into();
    colors.border = theme.border.into();
    colors.input = theme.surface.into();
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

/// Whether `theme` reads as a dark palette, used to pick which kit preset
/// [`kit_colors`] starts from. Luminance rather than a stored flag, so a theme built any
/// other way (a future custom palette) is classified the same way a person would see it.
fn is_dark(theme: &Theme) -> bool {
    relative_luminance(theme.background) < 0.5
}

/// WCAG relative luminance of an sRGB color (gamma-decoded channels, Rec. 709 weights).
fn relative_luminance(color: Rgba) -> f32 {
    fn channel(c: f32) -> f32 {
        if c <= 0.03928 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    }
    0.2126 * channel(color.r) + 0.7152 * channel(color.g) + 0.0722 * channel(color.b)
}

/// WCAG contrast ratio between two colors, always >= 1.0 regardless of argument order.
pub fn contrast_ratio(a: Rgba, b: Rgba) -> f32 {
    let (la, lb) = (relative_luminance(a), relative_luminance(b));
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BODY_TEXT_MIN: f32 = 4.5;
    const UI_BORDER_MIN: f32 = 3.0;

    fn assert_each_palette(label: &str, theme: Theme) {
        for (name, bg) in [("background", theme.background), ("surface", theme.surface)] {
            assert!(
                contrast_ratio(theme.text, bg) >= BODY_TEXT_MIN,
                "{label}: text on {name} is only {:.2}:1",
                contrast_ratio(theme.text, bg)
            );
            assert!(
                contrast_ratio(theme.text_muted, bg) >= BODY_TEXT_MIN,
                "{label}: text_muted on {name} is only {:.2}:1",
                contrast_ratio(theme.text_muted, bg)
            );
            assert!(
                contrast_ratio(theme.danger, bg) >= BODY_TEXT_MIN,
                "{label}: danger on {name} is only {:.2}:1",
                contrast_ratio(theme.danger, bg)
            );
            assert!(
                contrast_ratio(theme.border, bg) >= UI_BORDER_MIN,
                "{label}: border on {name} is only {:.2}:1",
                contrast_ratio(theme.border, bg)
            );
            assert!(
                contrast_ratio(theme.border_focus, bg) >= UI_BORDER_MIN,
                "{label}: border_focus on {name} is only {:.2}:1",
                contrast_ratio(theme.border_focus, bg)
            );
        }
        assert!(
            contrast_ratio(theme.accent_text, theme.accent) >= BODY_TEXT_MIN,
            "{label}: accent_text on accent is only {:.2}:1",
            contrast_ratio(theme.accent_text, theme.accent)
        );
        // Selected text in a `TextInput` still has to be readable.
        assert!(
            contrast_ratio(theme.text, theme.selection) >= BODY_TEXT_MIN,
            "{label}: text on selection is only {:.2}:1",
            contrast_ratio(theme.text, theme.selection)
        );
        // And the selection has to be visibly different from the box it sits in.
        assert!(
            contrast_ratio(theme.selection, theme.surface) >= 1.5,
            "{label}: selection on surface is only {:.2}:1",
            contrast_ratio(theme.selection, theme.surface)
        );
    }

    #[test]
    fn dark_palette_meets_the_contrast_bar() {
        assert_each_palette("dark", Theme::dark());
    }

    #[test]
    fn light_palette_meets_the_contrast_bar() {
        assert_each_palette("light", Theme::light());
    }

    #[test]
    fn the_ai_badge_is_readable_and_distinct_from_the_explicit_badge() {
        for (label, theme) in [("dark", Theme::dark()), ("light", Theme::light())] {
            assert!(
                contrast_ratio(theme.ai_badge_text, theme.ai_badge_bg) >= BODY_TEXT_MIN,
                "{label}: ai_badge_text on ai_badge_bg is only {:.2}:1",
                contrast_ratio(theme.ai_badge_text, theme.ai_badge_bg)
            );
            assert_ne!(
                theme.ai_badge_bg, theme.surface_active,
                "{label}: the AI pill must not look like the neutral explicit pill"
            );
            assert_ne!(
                theme.ai_badge_text, theme.text_muted,
                "{label}: the AI pill's text must not look like the neutral explicit pill"
            );
        }
    }

    #[test]
    fn appearance_picks_the_matching_palette() {
        assert_eq!(
            Theme::for_appearance(WindowAppearance::Dark).background,
            Theme::dark().background
        );
        assert_eq!(
            Theme::for_appearance(WindowAppearance::VibrantDark).background,
            Theme::dark().background
        );
        assert_eq!(
            Theme::for_appearance(WindowAppearance::Light).background,
            Theme::light().background
        );
        assert_eq!(
            Theme::for_appearance(WindowAppearance::VibrantLight).background,
            Theme::light().background
        );
    }

    #[test]
    fn an_override_wins_over_the_system_appearance() {
        // The system says dark; the user said light.
        assert_eq!(
            Theme::for_choice(ThemeChoice::Light, WindowAppearance::Dark).background,
            Theme::light().background
        );
        assert_eq!(
            Theme::for_choice(ThemeChoice::Dark, WindowAppearance::Light).background,
            Theme::dark().background
        );
    }

    #[test]
    fn following_the_system_still_follows_it() {
        for (appearance, expected) in [
            (WindowAppearance::Dark, Theme::dark().background),
            (WindowAppearance::VibrantDark, Theme::dark().background),
            (WindowAppearance::Light, Theme::light().background),
            (WindowAppearance::VibrantLight, Theme::light().background),
        ] {
            assert_eq!(
                Theme::for_choice(ThemeChoice::System, appearance).background,
                expected
            );
        }
    }

    #[test]
    fn contrast_ratio_is_order_independent_and_at_least_one() {
        let white = rgb(0xffffff);
        let black = rgb(0x000000);
        assert_eq!(contrast_ratio(white, black), contrast_ratio(black, white));
        assert!(contrast_ratio(white, white) >= 1.0);
    }

    #[test]
    fn dark_and_light_are_told_apart_by_luminance() {
        assert!(is_dark(&Theme::dark()));
        assert!(!is_dark(&Theme::light()));
    }

    #[test]
    fn syncing_maps_our_tokens_onto_the_kit_palette() {
        let dark = kit_colors(&Theme::dark());
        assert_eq!(dark.background, Theme::dark().background.into());
        assert_eq!(dark.foreground, Theme::dark().text.into());
        assert_eq!(dark.border, Theme::dark().border.into());
        assert_eq!(dark.primary, Theme::dark().accent.into());
        assert_eq!(dark.primary_foreground, Theme::dark().accent_text.into());
        assert_eq!(dark.danger, Theme::dark().danger.into());
        assert_eq!(dark.ring, Theme::dark().border_focus.into());
        assert_eq!(dark.caret, Theme::dark().accent.into());
        assert_eq!(dark.selection, Theme::dark().selection.into());

        let light = kit_colors(&Theme::light());
        assert_eq!(light.background, Theme::light().background.into());
        assert_ne!(
            dark.background, light.background,
            "the two palettes must differ"
        );
    }

    #[test]
    fn syncing_maps_the_scrollbar_tokens_onto_the_kit_palette() {
        for theme in [Theme::dark(), Theme::light()] {
            let colors = kit_colors(&theme);
            assert_eq!(
                colors.scrollbar.a, 0.0,
                "the track must stay transparent, not paint a visible bar"
            );
            assert_eq!(
                colors.scrollbar_thumb,
                Hsla::from(theme.text_muted).alpha(0.55)
            );
            assert_eq!(
                colors.scrollbar_thumb_hover,
                Hsla::from(theme.text_muted).alpha(0.85)
            );
            // The hover thumb must read as more present than the resting one, on both
            // palettes, not just carry a different number.
            assert!(colors.scrollbar_thumb_hover.a > colors.scrollbar_thumb.a);
        }
    }
}
