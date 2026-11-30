use gpui::{AnyElement, Context, IntoElement, SharedString, Styled, div, prelude::*};

use crate::app::AppShell;
use crate::theme::Theme;

use super::controls::button;
use super::{section, setting_row, toggle_row};

impl AppShell {
    /// "Hidden music": the clean-edition preference and the block list, with one
    /// "Unblock" row per blocked artist and track. This is the only place a block can be
    /// undone — the context menu that made it is on a row the filter has since hidden.
    pub(crate) fn settings_blocked(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let settings = self.settings.current();
        let prefer_clean = settings.prefer_clean;
        let mut rows = vec![setting_row(
            theme,
            "Prefer clean versions",
            Some(
                "When an album or track comes in both editions, show the clean one. \
                 Tracks TIDAL only has an explicit edition of are unaffected."
                    .into(),
            ),
            toggle_row(
                theme,
                "prefer-clean",
                prefer_clean,
                cx.listener(move |shell, _event, _window, cx| {
                    shell.edit_settings(|settings| settings.prefer_clean = !prefer_clean, cx);
                    shell.reload_filtered_views(cx);
                }),
            ),
        )];

        let allow_ai = settings.allow_ai_tracks;
        rows.push(setting_row(
            theme,
            "Allow AI-generated tracks",
            Some(
                "Off by default: tracks TIDAL labels as wholly AI-generated are kept out \
                 of radio stations and anything else Dunlin queues for you. Search still \
                 finds them, with their AI badge, so an exact title always comes up. \
                 Untagged AI tracks cannot be recognised by anyone."
                    .into(),
            ),
            toggle_row(
                theme,
                "allow-ai-tracks",
                allow_ai,
                cx.listener(move |shell, _event, _window, cx| {
                    shell.edit_settings(|settings| settings.allow_ai_tracks = !allow_ai, cx);
                }),
            ),
        ));

        if settings.blocked_artists.is_empty() && settings.blocked_tracks.is_empty() {
            rows.push(setting_row(
                theme,
                "Blocked artists and tracks",
                Some(
                    "Nothing is blocked. Right-click a track and pick \"Block this track\" \
                     or \"Block <artist>\"."
                        .into(),
                ),
                div().into_any_element(),
            ));
        }

        for blocked in settings.blocked_artists {
            let id = blocked.id.clone();
            rows.push(unblock_row(
                theme,
                format!("unblock-artist-{}", blocked.id),
                format!("{} (artist)", blocked.name),
                cx.listener(move |shell, _event, _window, cx| {
                    shell.unblock_artist(id.clone(), cx);
                }),
            ));
        }
        for blocked in settings.blocked_tracks {
            let id = blocked.id.clone();
            rows.push(unblock_row(
                theme,
                format!("unblock-track-{}", blocked.id),
                format!("{} — {}", blocked.title, blocked.artist_name),
                cx.listener(move |shell, _event, _window, cx| {
                    shell.unblock_track(id.clone(), cx);
                }),
            ));
        }

        section(theme, "Hidden music", rows)
    }
}

/// One blocked entry: who it is on the left, the "Unblock" button on the right. Side by
/// side rather than `setting_row`'s stack, because a list of ten blocks stacked three
/// lines each would fill the page.
fn unblock_row(
    theme: &Theme,
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> AnyElement {
    let id: SharedString = id.into();
    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(theme.gap)
        .py(theme.gap_small)
        .child(
            div()
                .flex_1()
                .min_w(gpui::px(0.0))
                .truncate()
                .text_color(theme.text)
                .child(label.into()),
        )
        .child(button(theme, id, "Unblock", on_click))
        .into_any_element()
}
