use gpui::Rgba;

use super::kit::kit_colors;
use super::{Theme, contrast_ratio};

const BODY_TEXT_MIN: f32 = 4.5;
const UI_BORDER_MIN: f32 = 3.0;

/// The specific ratios `docs/design/README.md`'s colour section claims as the lowest in
/// each palette, so a future colour edit that quietly erodes one of them fails loudly
/// here instead of only showing up as a hard-to-read row months later. A little slack
/// (`TOLERANCE`) for rounding in the README's own two-decimal figures.
#[test]
fn the_readme_s_documented_contrast_floors_still_hold() {
    const TOLERANCE: f32 = 0.03;
    let dark = Theme::dark();
    let light = Theme::light();
    for (label, ratio, documented, floor) in [
        (
            "dark: accent on surface_hover",
            contrast_ratio(dark.accent, dark.surface_hover),
            5.14,
            BODY_TEXT_MIN,
        ),
        (
            "light: accent on surface_hover",
            contrast_ratio(light.accent, light.surface_hover),
            5.35,
            BODY_TEXT_MIN,
        ),
        (
            "dark: text_muted on surface_hover",
            contrast_ratio(dark.text_muted, dark.surface_hover),
            6.09,
            BODY_TEXT_MIN,
        ),
        (
            "light: text_muted on surface_hover",
            contrast_ratio(light.text_muted, light.surface_hover),
            5.86,
            BODY_TEXT_MIN,
        ),
        (
            "dark: accent_text on accent",
            contrast_ratio(dark.accent_text, dark.accent),
            6.32,
            BODY_TEXT_MIN,
        ),
        (
            "light: accent_text on accent",
            contrast_ratio(light.accent_text, light.accent),
            6.54,
            BODY_TEXT_MIN,
        ),
        (
            "dark: border on surface",
            contrast_ratio(dark.border, dark.surface),
            3.70,
            UI_BORDER_MIN,
        ),
        (
            "light: border on surface",
            contrast_ratio(light.border, light.surface),
            3.91,
            UI_BORDER_MIN,
        ),
    ] {
        assert!(
            ratio >= floor,
            "{label} is {ratio:.2}:1, below the {floor}:1 bar"
        );
        assert!(
            (ratio - documented).abs() <= TOLERANCE,
            "{label} is {ratio:.2}:1, but docs/design/README.md documents {documented:.2}:1 \
             (more than {TOLERANCE} off — update one or the other)"
        );
    }
}

/// D-33: a text box has to be findable before it is ever focused. The kit's own
/// `Input` draws its resting outline from `ThemeColor::input`, not from our `border`
/// token directly — the regression was `kit_colors` leaving that one mapping on
/// `theme.surface` (the window's own background colour) while every other border in
/// the app already used `theme.border`, so an input box measured well under 1.2:1 and
/// read as empty space (`docs/screenshots/phase-37` has the before/after).
#[test]
fn the_kits_input_outline_meets_the_ui_border_bar() {
    for (label, theme) in [("dark", Theme::dark()), ("light", Theme::light())] {
        let input: Rgba = kit_colors(&theme).input.into();
        let ratio = contrast_ratio(input, theme.surface);
        assert!(
            ratio >= UI_BORDER_MIN,
            "{label}: the kit's input outline on surface is only {ratio:.2}:1"
        );
    }
}

/// The regression the owner actually hit: the playing row's title renders in `accent`
/// *as text*, on `surface_hover` (hover) and `surface_active` (the selected row), so
/// both need the 4.5:1 text bar, not just the 3:1 bar a decorative accent would need.
/// The first light accent (`#b8481a`) was 4.32:1 on `surface_hover` — checked against
/// only the 3:1 UI bar at the time, which it passed while still being unreadable as text.
#[test]
fn accent_as_text_reaches_the_body_text_bar_on_hover_and_active_surfaces() {
    for (label, theme) in [("dark", Theme::dark()), ("light", Theme::light())] {
        assert!(
            contrast_ratio(theme.accent, theme.surface_hover) >= BODY_TEXT_MIN,
            "{label}: accent as text on surface_hover is only {:.2}:1",
            contrast_ratio(theme.accent, theme.surface_hover)
        );
        assert!(
            contrast_ratio(theme.accent, theme.surface_active) >= BODY_TEXT_MIN,
            "{label}: accent as text on surface_active is only {:.2}:1",
            contrast_ratio(theme.accent, theme.surface_active)
        );
    }
}

/// The hue of an sRGB colour in degrees (0..360), for telling two swatches apart by eye
/// rather than by exact value — the same HSL hue a design tool would show.
fn hue_degrees(c: Rgba) -> f32 {
    let (r, g, b) = (c.r, c.g, c.b);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;
    if delta <= f32::EPSILON {
        return 0.0;
    }
    let hue = if max == r {
        60.0 * (((g - b) / delta).rem_euclid(6.0))
    } else if max == g {
        60.0 * (((b - r) / delta) + 2.0)
    } else {
        60.0 * (((r - g) / delta) + 4.0)
    };
    hue.rem_euclid(360.0)
}

/// Point 1 became the accent this phase (it used to be the old blue), which crowded it
/// next to the already-warm point that used to sit right beside it — `eq_point_colors`
/// is reordered, not just recoloured at index 0, so every pair of points adjacent on the
/// graph (the array is drawn in frequency order, so index neighbours — including the
/// wrap from the last point back to the first) stays tellable apart by hue alone.
#[test]
fn eq_point_colors_stay_apart() {
    const MIN_ADJACENT_HUE_GAP: f32 = 25.0;
    for (label, theme) in [("dark", Theme::dark()), ("light", Theme::light())] {
        let hues: Vec<f32> = theme
            .eq_point_colors
            .iter()
            .map(|c| hue_degrees(*c))
            .collect();
        for i in 0..hues.len() {
            let j = (i + 1) % hues.len();
            let raw = (hues[i] - hues[j]).abs();
            let gap = raw.min(360.0 - raw);
            assert!(
                gap >= MIN_ADJACENT_HUE_GAP,
                "{label}: points {} and {} are only {gap:.1} degrees apart ({:.1} vs {:.1})",
                i + 1,
                j + 1,
                hues[i],
                hues[j]
            );
        }
    }
}
