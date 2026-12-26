use gpui::{IntoElement, SharedString, Styled, div, prelude::*, px};

use crate::components::badges::{ai_badge, explicit_badge};
use crate::theme::Theme;
use crate::theme::type_scale::TypeScaleExt;

/// A track row's first line: the title, with the "E" (explicit) and "AI" badges
/// immediately after the title text.
///
/// The title box is `flex_initial` — grow 0, shrink 1, basis auto — on purpose, not
/// `flex_1`: a growing title box fills the whole title column, which strands the badges
/// against the column's far right edge, a few hundred pixels from the text they label,
/// whenever the title is shorter than the column. Hugging its text instead puts them one
/// `gap_small` after the last glyph. `min_w(0)` plus `truncate()` still let the title
/// give way — ellipsis first — when the row is too narrow for title and badges together,
/// and the badges are `flex_shrink_0`, so that space comes out of the title and never
/// out of a clipped badge.
///
/// Both boxes are children of one `items_center` row, so each badge's text sits on the
/// title's own line — the upper of the row's two lines, the artist/album line being the
/// lower one.
///
/// `key` identifies the row this line belongs to; it must be unique among the rows shown
/// at once, since the AI badge's tooltip needs a stable element id (a queue can hold the
/// same track twice, so the track id alone is not enough).
pub(crate) fn track_title_line(
    theme: &Theme,
    title: SharedString,
    explicit: bool,
    ai: bool,
    playing: bool,
    key: &str,
) -> impl IntoElement + use<> {
    div()
        .flex()
        .flex_row()
        .items_center()
        .min_w(px(0.0))
        .gap(theme.gap_small)
        .child(
            div()
                .flex_initial()
                .min_w(px(0.0))
                .text_color(if playing { theme.accent } else { theme.text })
                .type_body_strong()
                .truncate()
                // Compiled out of release builds; this module's layout tests read the
                // box's painted bounds through it.
                .debug_selector(|| format!("track-title-{key}"))
                .child(title),
        )
        // Added only when there is a badge to put in it: an always-present empty box
        // would still take the line's gap, leaving every title trailed by a stray
        // sliver of space.
        .when(explicit || ai, |line| {
            line.child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .flex_shrink_0()
                    .gap(theme.gap_small)
                    .debug_selector(|| format!("track-badges-{key}"))
                    .when(explicit, |badges| badges.child(explicit_badge(theme)))
                    .when(ai, |badges| {
                        badges.child(ai_badge(theme, format!("track-{key}")))
                    }),
            )
        })
}

#[cfg(test)]
mod tests {
    use gpui::{Bounds, Context, Pixels, Render, TestAppContext, VisualTestContext, Window};

    use super::*;

    /// Wide enough that a short title leaves most of the line empty — the situation the
    /// old `flex_1` title box got wrong, by handing all of that emptiness to the title
    /// and pushing the badges to the far end of it.
    const LINE_WIDTH: Pixels = px(400.0);

    /// Two title lines of the same width, both carrying both badges: one short title,
    /// and one far too long to fit.
    struct TitleLines;

    impl Render for TitleLines {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            let theme = Theme::dark();
            div()
                .flex()
                .flex_col()
                .child(div().w(LINE_WIDTH).child(track_title_line(
                    &theme,
                    "Short".into(),
                    true,
                    true,
                    false,
                    "short",
                )))
                .child(
                    div().w(LINE_WIDTH).child(track_title_line(
                        &theme,
                        "A deliberately very long track title that cannot possibly fit on one \
                         line this narrow"
                            .into(),
                        true,
                        true,
                        false,
                        "long",
                    )),
                )
        }
    }

    fn draw(cx: &mut TestAppContext) -> &mut VisualTestContext {
        let (_, cx) = cx.add_window_view(|_, _| TitleLines);
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx
    }

    fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> Bounds<Pixels> {
        cx.debug_bounds(selector)
            .unwrap_or_else(|| panic!("{selector} did not paint"))
    }

    fn right_edge(bounds: Bounds<Pixels>) -> Pixels {
        bounds.origin.x + bounds.size.width
    }

    #[gpui::test]
    fn the_badges_follow_a_short_title_instead_of_the_column_s_right_edge(cx: &mut TestAppContext) {
        let cx = draw(cx);
        let title = bounds(cx, "track-title-short");
        let badges = bounds(cx, "track-badges-short");

        let gap = badges.origin.x - right_edge(title);
        assert_eq!(
            gap,
            Theme::dark().gap_small,
            "the badges must sit one small gap after the title, not {gap:?} away"
        );
        // And title and badges together must land nowhere near the far end of the line:
        // that is what `flex_1` on the title box used to do to them.
        assert!(
            right_edge(badges) < title.origin.x + LINE_WIDTH / 2.0,
            "a short title's badges ended up at the right-hand end of the line"
        );
    }

    #[gpui::test]
    fn the_badges_sit_on_the_title_s_own_text_line(cx: &mut TestAppContext) {
        let cx = draw(cx);
        for (row, title_selector, badges_selector) in [
            ("short", "track-title-short", "track-badges-short"),
            ("long", "track-title-long", "track-badges-long"),
        ] {
            let title = bounds(cx, title_selector);
            let badges = bounds(cx, badges_selector);
            assert_eq!(
                badges.center().y,
                title.center().y,
                "{row}: the badges are off the title's own line"
            );
        }
    }

    #[gpui::test]
    fn a_too_long_title_truncates_rather_than_pushing_the_badges_out(cx: &mut TestAppContext) {
        let cx = draw(cx);
        let title = bounds(cx, "track-title-long");
        let badges = bounds(cx, "track-badges-long");
        let short_badges = bounds(cx, "track-badges-short");
        let gap = Theme::dark().gap_small;

        assert_eq!(
            badges.size.width, short_badges.size.width,
            "the long title squeezed the badges instead of giving way itself"
        );
        assert!(
            right_edge(badges) <= title.origin.x + LINE_WIDTH,
            "the long title pushed the badges past the line's right edge"
        );
        assert_eq!(
            badges.origin.x - right_edge(title),
            gap,
            "the truncated title must still end one small gap before the badges"
        );
        // The title gave up exactly the space the badges and that gap need, no more.
        assert_eq!(
            title.size.width,
            LINE_WIDTH - short_badges.size.width - gap,
            "the title did not shrink to the space the badges left it"
        );
    }
}
