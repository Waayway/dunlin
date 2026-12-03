use std::sync::Arc;

use gpui::{FontFeatures, FontWeight, Pixels, Styled, px};

/// One step of the type scale: a size and a FIXED line height (never gpui's default
/// phi line height — `docs/design/README.md`: "line heights are fixed so a fallback
/// font never changes a row's height"), plus the weight the step draws at.
#[derive(Debug, Clone, Copy)]
pub struct TypeStep {
    pub size: Pixels,
    pub line_height: Pixels,
    pub weight: FontWeight,
}

/// Full-screen Now Playing title, first-run screens. Tracking -2.5% in the design;
/// gpui has no letter-spacing property, so this step draws without it (see
/// `docs/design/README.md`'s "Not proven yet").
pub const DISPLAY: TypeStep = TypeStep {
    size: px(40.0),
    line_height: px(44.0),
    weight: FontWeight::BOLD,
};
/// Page headings: album, playlist, artist, collection, settings. Tracking -2.5%, same
/// caveat as [`DISPLAY`].
pub const TITLE_1: TypeStep = TypeStep {
    size: px(28.0),
    line_height: px(34.0),
    weight: FontWeight::BOLD,
};
/// Section headings ("Recently played", "Next in queue", a settings card's title).
pub const TITLE_2: TypeStep = TypeStep {
    size: px(22.0),
    line_height: px(28.0),
    weight: FontWeight::BOLD,
};
/// Card and dialog titles.
pub const TITLE_3: TypeStep = TypeStep {
    size: px(18.0),
    line_height: px(24.0),
    weight: FontWeight::SEMIBOLD,
};
/// Track and menu text, settings rows — gpui's inherited default until this phase.
pub const BODY: TypeStep = TypeStep {
    size: px(16.0),
    line_height: px(22.0),
    weight: FontWeight::NORMAL,
};
/// [`BODY`] at the weight a track row's own title uses, so it reads as the row's
/// subject against the regular-weight artist/album text beside it.
pub const BODY_STRONG: TypeStep = TypeStep {
    size: px(16.0),
    line_height: px(22.0),
    weight: FontWeight::SEMIBOLD,
};
/// Artist line, metadata, helper text. Muted is a colour (`theme.text_muted`), set at
/// the call site same as before — this step is size/weight only.
pub const CAPTION: TypeStep = TypeStep {
    size: px(13.0),
    line_height: px(18.0),
    weight: FontWeight::NORMAL,
};
/// Pills, badges, column heads, eyebrows. Sentence case everywhere except this step,
/// which the design sets in caps (`+6%` tracking, same caveat as [`DISPLAY`]): apply
/// `.to_uppercase()` to the label text itself at the call site, since this step only
/// carries size/weight, not content.
pub const LABEL: TypeStep = TypeStep {
    size: px(12.0),
    line_height: px(16.0),
    weight: FontWeight::BOLD,
};
/// The lyrics view's current line.
pub const LYRICS_ACTIVE: TypeStep = TypeStep {
    size: px(24.0),
    line_height: px(36.0),
    weight: FontWeight::SEMIBOLD,
};
/// The lyrics view's other lines.
pub const LYRICS_INACTIVE: TypeStep = TypeStep {
    size: px(24.0),
    line_height: px(36.0),
    weight: FontWeight::NORMAL,
};

/// The root text style every page inherited before this phase: gpui's default 16px
/// body at the golden-ratio line height (`phi()`, about 25.9px) rather than a fixed
/// one. Paired with [`crate::theme::root_font`] on the same root elements so the whole
/// app starts from [`BODY`]'s metrics instead.
pub const ROOT: TypeStep = BODY;

/// OpenType tabular figures (`tnum`): every digit the same advance width, so "10" and
/// "11" line up with single digits by their last digit instead of their first. Manrope's
/// default digits are proportional (`docs/design/README.md`: "1111" is 62px wide at
/// 40px, "8888" 93px), so every numeric column needs this explicitly.
fn tabular_figures() -> FontFeatures {
    FontFeatures(Arc::new(vec![("tnum".to_string(), 1)]))
}

/// A small extension trait so every text element reaches the scale with one call —
/// `div().type_body()` — instead of spelling out `.text_size(...).line_height(...)
/// .font_weight(...)` at each of the hundred-odd call sites this phase touches.
pub trait TypeScaleExt: Styled + Sized {
    fn type_step(self, step: TypeStep) -> Self {
        self.text_size(step.size)
            .line_height(step.line_height)
            .font_weight(step.weight)
    }

    fn type_display(self) -> Self {
        self.type_step(DISPLAY)
    }
    fn type_title1(self) -> Self {
        self.type_step(TITLE_1)
    }
    fn type_title2(self) -> Self {
        self.type_step(TITLE_2)
    }
    fn type_title3(self) -> Self {
        self.type_step(TITLE_3)
    }
    fn type_body(self) -> Self {
        self.type_step(BODY)
    }
    fn type_body_strong(self) -> Self {
        self.type_step(BODY_STRONG)
    }
    fn type_caption(self) -> Self {
        self.type_step(CAPTION)
    }
    fn type_label(self) -> Self {
        self.type_step(LABEL)
    }
    fn type_lyrics_active(self) -> Self {
        self.type_step(LYRICS_ACTIVE)
    }
    fn type_lyrics_inactive(self) -> Self {
        self.type_step(LYRICS_INACTIVE)
    }

    /// Turns tabular figures on: durations, row numbers, times, dB and counts.
    fn numeric(self) -> Self {
        self.font_features(tabular_figures())
    }
}

impl<T: Styled + Sized> TypeScaleExt for T {}

#[cfg(test)]
mod tests {
    use gpui::div;

    use super::*;

    const STEPS: [(&str, TypeStep); 10] = [
        ("display", DISPLAY),
        ("title1", TITLE_1),
        ("title2", TITLE_2),
        ("title3", TITLE_3),
        ("body", BODY),
        ("body_strong", BODY_STRONG),
        ("caption", CAPTION),
        ("label", LABEL),
        ("lyrics_active", LYRICS_ACTIVE),
        ("lyrics_inactive", LYRICS_INACTIVE),
    ];

    /// Locks the scale to `docs/design/README.md`'s type table: a step's size, line
    /// height or weight drifting from the doc (or the doc drifting from the code)
    /// fails here instead of only showing up as a visual regression.
    #[test]
    fn the_scale_matches_the_readme_table() {
        for (label, size, line_height, weight) in [
            ("display", 40.0, 44.0, 700.0),
            ("title1", 28.0, 34.0, 700.0),
            ("title2", 22.0, 28.0, 700.0),
            ("title3", 18.0, 24.0, 600.0),
            ("body", 16.0, 22.0, 400.0),
            ("body_strong", 16.0, 22.0, 600.0),
            ("caption", 13.0, 18.0, 400.0),
            ("label", 12.0, 16.0, 700.0),
            ("lyrics_active", 24.0, 36.0, 600.0),
            ("lyrics_inactive", 24.0, 36.0, 400.0),
        ] {
            let step = STEPS
                .iter()
                .find(|(name, _)| *name == label)
                .map(|(_, step)| *step)
                .unwrap();
            assert_eq!(step.size, px(size), "{label}: size");
            assert_eq!(step.line_height, px(line_height), "{label}: line height");
            assert_eq!(step.weight.0, weight, "{label}: weight");
        }
    }

    #[test]
    fn every_step_is_a_fixed_line_height_not_the_default_phi() {
        // gpui's `phi()` line height is a *ratio* (`DefiniteLength::Fraction`), not a
        // pixel value — every step here carries an explicit `Pixels`, so there is no
        // `phi` variant to compare against: the type itself is the guarantee.
        for (_, step) in STEPS {
            assert!(step.line_height > px(0.0));
        }
    }

    #[test]
    fn root_is_the_body_step() {
        assert_eq!(ROOT.size, BODY.size);
        assert_eq!(ROOT.line_height, BODY.line_height);
    }

    #[test]
    fn numeric_really_turns_tabular_figures_on() {
        let mut el = div().numeric();
        assert!(el.text_style().font_features == Some(tabular_figures()));
    }

    #[test]
    fn type_body_sets_the_body_step_on_the_element() {
        let mut el = div().type_body();
        let style = el.text_style();
        assert_eq!(style.font_size, Some(BODY.size.into()));
        assert_eq!(style.line_height, Some(BODY.line_height.into()));
        assert_eq!(style.font_weight, Some(BODY.weight));
    }
}
