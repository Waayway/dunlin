use app_settings::ThemeChoice;
use gpui::{Hsla, WindowAppearance};

use super::kit::kit_colors;
use super::{Theme, contrast_ratio, is_dark, relative_luminance};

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
    let white = gpui::rgb(0xffffff);
    let black = gpui::rgb(0x000000);
    assert_eq!(contrast_ratio(white, black), contrast_ratio(black, white));
    assert!(contrast_ratio(white, white) >= 1.0);
}

#[test]
fn dark_and_light_are_told_apart_by_luminance() {
    assert!(is_dark(&Theme::dark()));
    assert!(!is_dark(&Theme::light()));
}

/// D-19: a dialog's scrim has to actually dim the page behind it — translucent enough
/// that the page stays recognisable, opaque enough that the dialog on top of it reads
/// as the thing in focus. Blended over white (the brightest anything behind it could
/// be, light palette's own `surface`) rather than each theme's own background, which
/// for the dark palette is already near-black and leaves no room to show a drop.
#[test]
fn the_scrim_meaningfully_dims_whatever_is_behind_it() {
    for (label, theme) in [("dark", Theme::dark()), ("light", Theme::light())] {
        assert!(
            (0.3..0.8).contains(&theme.scrim.a),
            "{label}: scrim alpha {} is not a believable translucent overlay",
            theme.scrim.a
        );
    }
    let white = gpui::rgb(0xffffff);
    let dimmed = relative_luminance(white.blend(Theme::dark().scrim));
    assert!(
        dimmed < 0.5,
        "scrim over white barely dims it ({dimmed:.3})"
    );
    assert_eq!(
        Theme::dark().scrim,
        Theme::light().scrim,
        "one scrim colour dims either palette's page the same way"
    );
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
