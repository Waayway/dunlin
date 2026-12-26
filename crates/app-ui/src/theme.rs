use app_settings::ThemeChoice;
use gpui::component::{Theme as KitTheme, ThemeMode};
use gpui::{App, Global, Pixels, Rgba, WindowAppearance};

#[cfg(test)]
mod contrast_tests;
mod dark;
mod fonts;
mod kit;
mod light;
mod sizes;
#[cfg(test)]
mod tests;
pub mod type_scale;

pub use fonts::register as register_fonts;
pub(crate) use fonts::root_font;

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
    /// The dimmed backdrop behind a modal dialog (D-19): translucent, so the page is
    /// still recognisable through it, and the same colour on both palettes — it dims
    /// whatever is behind it rather than reading as part of either theme.
    pub scrim: Rgba,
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
    /// Cards and menus: the settings page's titled sections, the command palette's
    /// result rows.
    pub radius_md: Pixels,
    /// Sheets and dialogs: the confirm/new-playlist modal, the command palette's own
    /// overlay.
    pub radius_lg: Pixels,
    pub gap: Pixels,
    pub gap_small: Pixels,
    pub padding: Pixels,
    /// The outer margin of a page's own content, inside `content_area` — bigger than
    /// [`Self::padding`] (which every smaller box: a card, a dialog, the sidebar, the
    /// player bar, still uses) so a page's edges read as more generous than its own
    /// internals.
    pub page_padding: Pixels,
    /// A track row's leading number column at its minimum, 3 characters, right-aligned.
    /// A list whose numbers are longer (see `components::track_row::number_chars`) grows
    /// the column by [`Self::row_number_extra_char_width`] per extra character, so a
    /// 12,000-track list fits as well as a 12-track one, and every row of one list shares
    /// one width so titles still line up.
    pub row_number_width: Pixels,
    pub row_number_extra_char_width: Pixels,
    /// Small square covers: sidebar playlist entries, "Add to playlist" submenu rows,
    /// and a track row's own leading cover thumbnail.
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

    /// Lyrics are read from across a room: `theme::type_scale::LYRICS_ACTIVE`/
    /// `LYRICS_INACTIVE` carry the size, this is the extra gap between lines on top of
    /// that, rather than the body spacing every other page uses.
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
    /// D-13: the invisible click/drag target around a rail, well past its painted
    /// thickness — a target this thin otherwise needs pixel-perfect aim just to grab.
    pub rail_hit_height: Pixels,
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
        dark::palette()
    }

    /// A calm, off-white light palette at the same contrast bar as `dark`.
    pub fn light() -> Self {
        light::palette()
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
    let colors = kit::kit_colors(&theme);
    let font_family = fonts::family();
    KitTheme::update(cx, |kit| {
        kit.colors = colors;
        kit.font_family = font_family;
    });
    cx.set_global(theme);
}

/// Whether `theme` reads as a dark palette, used to pick which kit preset
/// [`kit::kit_colors`] starts from. Luminance rather than a stored flag, so a theme built
/// any other way (a future custom palette) is classified the same way a person would see
/// it.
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
