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
                if !matches!(self.history_recent, Loadable::NotRequested) {
                    return;
                }
                self.history_recent = Loadable::Loading;
                let history = self.services.history.clone();
                let query = recent_query(&self.inputs.history_filter_text(cx), self.history_page);
                let generation = self.history_generation;
                self.load(
                    cx,
                    async move { history.recent(query).await },
                    move |shell, loaded| {
                        // A keystroke that landed while this was in flight has already
                        // started a newer load; its result is the one to keep.
                        if shell.history_generation == generation {
                            shell.history_recent = loaded;
                        }
                    },
                );
            }
            HistoryTab::MostPlayed => {
                if !matches!(self.history_top, Loadable::NotRequested) {
                    return;
                }
                self.history_top = Loadable::Loading;
                let history = self.services.history.clone();
                let period =
                    app_core::TopPeriod::since(history_state::most_played_since(self.now_unix()));
                self.load(
                    cx,
                    async move {
                        let tracks = history.top_tracks(period, history_state::TOP_LIMIT).await?;
                        let artists = history
                            .top_artists(period, history_state::TOP_LIMIT)
                            .await?;
                        Ok(HistoryTop { tracks, artists })
                    },
                    |shell, loaded| {
                        shell.history_top = loaded;
                    },
                );
            }
        }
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
        div()
            .id(SharedString::from(id))
            .px(theme.gap)
            .py(theme.gap_small)
            .rounded(theme.radius_small)
            .cursor_pointer()
            .bg(if active {
                theme.accent
            } else {
                theme.surface_active
            })
            .text_color(if active {
                theme.accent_text
            } else {
                theme.text
            })
            // Only when it is not the selected tab: hovering an active one would swap the
            // accent background for the hover grey and leave `accent_text` (near-black in
            // the dark theme) on it, which is unreadable.
            .when(!active, |row| row.hover(|row| row.bg(theme.surface_hover)))
            .type_body()
            .on_click(cx.listener(move |this, _event, _window, cx| {
                this.set_history_tab(tab, cx);
            }))
            .child(label)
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
