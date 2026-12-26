use std::time::{SystemTime, UNIX_EPOCH};

use app_core::BoxFuture;
use gpui::{Context, IntoElement, SharedString, Styled, div, prelude::*};

use crate::app::AppShell;
use crate::history_state::{self, HistoryTab, HistoryTop};
use crate::loadable::Loadable;
use crate::pages::history::recent_query;
use crate::theme::Theme;
use crate::theme::type_scale::TypeScaleExt;

impl AppShell {
    /// Now, in Unix seconds — what "3 hours ago" and the 30-day window are measured
    /// against.
    pub(crate) fn now_unix(&self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|since| since.as_secs())
            .unwrap_or_default()
    }

    /// Loads whichever tab is showing, the first time it renders and after anything
    /// invalidates it (a filter change, a page change, a delete, a clear) resets the
    /// field to `NotRequested` — the same lazy pattern every other page uses.
    pub(crate) fn ensure_history_loaded(&mut self, cx: &mut Context<Self>) {
        match self.history_tab {
            HistoryTab::Recent => {
                if matches!(self.history_recent, Loadable::NotRequested) {
                    self.load_recent(cx);
                }
            }
            HistoryTab::MostPlayed => {
                if matches!(self.history_top, Loadable::NotRequested) {
                    self.load_history_top(cx);
                }
            }
        }
    }

    /// Re-asks for whichever tab is showing, even if it already loaded (D4): entering
    /// the History page from the sidebar used to trust a page loaded once, ever, which
    /// meant a play recorded since the last visit never showed up until a restart.
    /// Unlike the lazy load above, this can find the field already `Ready` — the loader
    /// methods below only blank it when they do not, so the old rows stay on screen
    /// while this one is in flight.
    pub(crate) fn refresh_history(&mut self, cx: &mut Context<Self>) {
        match self.history_tab {
            HistoryTab::Recent => self.load_recent(cx),
            HistoryTab::MostPlayed => self.load_history_top(cx),
        }
    }

    fn load_recent(&mut self, cx: &mut Context<Self>) {
        self.history_generation += 1;
        let generation = self.history_generation;
        if !matches!(self.history_recent, Loadable::Ready(_)) {
            self.history_recent = Loadable::Loading;
        }
        let history = self.services.history.clone();
        let query = recent_query(&self.inputs.history_filter_text(cx), self.history_page);
        self.load(
            cx,
            async move { history.recent(query).await },
            move |shell, loaded| {
                // A keystroke (or a fresh visit) that landed while this was in flight
                // has already started a newer load; its result is the one to keep.
                if shell.history_generation == generation {
                    shell.history_recent = loaded;
                }
            },
        );
    }

    fn load_history_top(&mut self, cx: &mut Context<Self>) {
        self.history_generation += 1;
        let generation = self.history_generation;
        if !matches!(self.history_top, Loadable::Ready(_)) {
            self.history_top = Loadable::Loading;
        }
        let history = self.services.history.clone();
        let period = app_core::TopPeriod::since(history_state::most_played_since(self.now_unix()));
        self.load(
            cx,
            async move {
                let tracks = history.top_tracks(period, history_state::TOP_LIMIT).await?;
                let artists = history
                    .top_artists(period, history_state::TOP_LIMIT)
                    .await?;
                Ok(HistoryTop { tracks, artists })
            },
            move |shell, loaded| {
                if shell.history_generation == generation {
                    shell.history_top = loaded;
                }
            },
        );
    }

    pub(crate) fn set_history_tab(&mut self, tab: HistoryTab, cx: &mut Context<Self>) {
        self.history_tab = tab;
        cx.notify();
    }

    /// The filter box changed. Every change goes back to the first page and re-runs the
    /// query: it is a local SQLite read, so there is nothing to debounce, but
    /// `reload_recent`'s generation counter still guards against two reads completing
    /// out of order.
    pub(crate) fn reload_history_filter(&mut self, cx: &mut Context<Self>) {
        self.history_page = 0;
        self.reload_recent(cx);
    }

    pub(crate) fn change_history_page(&mut self, delta: i64, cx: &mut Context<Self>) {
        let page = (self.history_page as i64 + delta).max(0) as u32;
        if page == self.history_page {
            return;
        }
        self.history_page = page;
        self.reload_recent(cx);
    }

    pub(crate) fn delete_history_entry(&mut self, id: i64, cx: &mut Context<Self>) {
        let history = self.services.history.clone();
        let step: BoxFuture<'static, ()> = Box::pin(async move {
            let _ = history.delete(id).await;
        });
        self.run_background_steps(vec![step], cx);
        // The delete runs in the background; reset both tabs so whichever is looked at
        // next re-reads rather than showing the row that is on its way out.
        self.reload_recent(cx);
        self.history_top = Loadable::NotRequested;
    }

    pub(crate) fn ask_clear_history(&mut self, cx: &mut Context<Self>) {
        self.pending_history_clear = true;
        cx.notify();
    }

    pub(crate) fn cancel_clear_history(&mut self, cx: &mut Context<Self>) {
        self.pending_history_clear = false;
        cx.notify();
    }

    pub(crate) fn confirm_clear_history(&mut self, cx: &mut Context<Self>) {
        self.pending_history_clear = false;
        let history = self.services.history.clone();
        let step: BoxFuture<'static, ()> = Box::pin(async move {
            let _ = history.clear().await;
        });
        self.run_background_steps(vec![step], cx);
        self.reload_recent(cx);
        self.history_top = Loadable::NotRequested;
    }

    fn reload_recent(&mut self, cx: &mut Context<Self>) {
        self.history_generation += 1;
        self.history_recent = Loadable::NotRequested;
        cx.notify();
    }

    pub(crate) fn history_tab_button(
        &mut self,
        theme: &Theme,
        id: &'static str,
        label: &'static str,
        tab: HistoryTab,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let active = self.history_tab == tab;
        self.segmented_tab(theme, id, label, active, cx, move |this, cx| {
            this.set_history_tab(tab, cx);
        })
    }

    pub(crate) fn clear_history_button(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        div()
            .id("history-clear")
            .px(theme.gap)
            .py(theme.gap_small)
            .rounded(theme.radius_small)
            .cursor_pointer()
            .bg(theme.surface_active)
            .text_color(theme.text)
            .hover(|row| row.bg(theme.surface_hover))
            .type_body()
            .on_click(cx.listener(|this, _event, _window, cx| {
                this.ask_clear_history(cx);
            }))
            .child("Clear history…")
    }

    pub(crate) fn history_delete_button(
        &mut self,
        theme: &Theme,
        id: i64,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        div()
            .id(SharedString::from(format!("history-delete-{id}")))
            .px(theme.gap_small)
            .rounded(theme.radius_small)
            .cursor_pointer()
            .bg(theme.surface_active)
            .text_color(theme.text)
            .hover(|row| row.bg(theme.surface_hover))
            .on_click(cx.listener(move |this, _event, _window, cx| {
                // Without this the row underneath would also fire and replay the track.
                cx.stop_propagation();
                this.delete_history_entry(id, cx);
            }))
            .child("✕")
    }

    /// Previous/next page, shown only when there is somewhere to go: a full page means
    /// there may be more, and any page past the first can go back.
    pub(crate) fn history_paging(
        &mut self,
        theme: &Theme,
        shown: usize,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let page = self.history_page;
        let has_previous = page > 0;
        let has_next = shown as u32 == history_state::PAGE_SIZE;
        if !has_previous && !has_next {
            return div().into_any_element();
        }
        let previous =
            has_previous.then(|| self.page_button(theme, "history-prev-page", "‹ Newer", -1, cx));
        let next = has_next.then(|| self.page_button(theme, "history-next-page", "Older ›", 1, cx));
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme.gap_small)
            .pt(theme.gap_small)
            .children(previous)
            .child(
                div()
                    .text_color(theme.text_muted)
                    .type_caption()
                    .numeric()
                    .child(format!("Page {}", page + 1)),
            )
            .children(next)
            .into_any_element()
    }

    fn page_button(
        &mut self,
        theme: &Theme,
        id: &'static str,
        label: &'static str,
        delta: i64,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        div()
            .id(SharedString::from(id))
            .px(theme.gap_small)
            .rounded(theme.radius_small)
            .cursor_pointer()
            .bg(theme.surface_active)
            .text_color(theme.text)
            .type_body()
            .hover(|row| row.bg(theme.surface_hover))
            .on_click(cx.listener(move |this, _event, _window, cx| {
                this.change_history_page(delta, cx);
            }))
            .child(label)
    }
}

#[cfg(test)]
mod shell_tests {
    use std::sync::Arc;

    use app_core::{Play, PlayContext};
    use app_fakes::build_tracks;
    use app_settings::{MemoryStore, SettingsHub};
    use gpui::base::Root;
    use gpui::{Entity, TestAppContext, WindowAppearance};

    use super::*;
    use crate::nav::NavAction;

    fn shell(cx: &mut TestAppContext) -> Entity<AppShell> {
        cx.update(|cx| {
            gpui::init(cx);
            crate::theme::set_theme(cx, crate::theme::Theme::dark());
        });
        let services = app_fakes::services();
        let settings = Arc::new(SettingsHub::load(Box::new(MemoryStore::new())));
        let mut built = None;
        cx.add_window_view(|window, cx| {
            let shell = cx.new(|cx| {
                AppShell::new(
                    services,
                    settings,
                    WindowAppearance::Dark,
                    None,
                    None,
                    window,
                    cx,
                )
            });
            built = Some(shell.clone());
            Root::new(shell, window, cx)
        });
        built.expect("the shell entity")
    }

    /// D4: History used to load once per session and never again, so a track played
    /// after the first visit stayed invisible until the app restarted.
    #[gpui::test]
    async fn revisiting_history_shows_a_play_recorded_since_the_last_visit(
        cx: &mut TestAppContext,
    ) {
        let shell = shell(cx);
        shell.update(cx, |shell, cx| shell.navigate(NavAction::GoHistory, cx));
        cx.run_until_parked();

        let history = shell.read_with(cx, |shell, _| shell.services.history.clone());
        let track = build_tracks().remove(0);
        pollster::block_on(history.record(Play {
            track: track.id.clone(),
            title: "Freshly Played".to_string(),
            artist_id: track.artist_id,
            artist_name: track.artist_name,
            album_id: track.album_id,
            album_title: track.album_title,
            cover: track.cover,
            duration: track.duration,
            quality: track.quality,
            played_at: 2_000_000_000,
            listened_secs: track.duration.as_secs(),
            context: PlayContext::None,
        }))
        .expect("the fake store accepts the play");

        // Leaving and revisiting the page is what a user actually does between plays.
        shell.update(cx, |shell, cx| shell.navigate(NavAction::GoHome, cx));
        shell.update(cx, |shell, cx| shell.navigate(NavAction::GoHistory, cx));
        cx.run_until_parked();

        shell.read_with(cx, |shell, _| {
            let rows = shell.history_recent.value().expect("the reload lands");
            assert!(
                rows.iter().any(|row| row.play.title == "Freshly Played"),
                "the newly recorded play is missing from a revisit: {rows:?}"
            );
        });
    }
}
