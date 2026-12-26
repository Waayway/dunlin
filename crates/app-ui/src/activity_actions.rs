use app_core::ActivityMonth;
use gpui::Context;

use crate::app::AppShell;
use crate::history_state::{self, HistoryTop};
use crate::loadable::Loadable;

impl AppShell {
    /// The month My Activity is showing: the current one until the user steps away from
    /// it. Resolved here rather than in `AppShell::new` so the shell's constructor still
    /// reads no clock.
    pub(crate) fn activity_month(&self) -> ActivityMonth {
        self.activity_month
            .unwrap_or_else(|| ActivityMonth::from_unix(self.now_unix()))
    }

    /// Loads the month's top tracks and artists the first time the page renders and
    /// after a month step — the same lazy `NotRequested` pattern the history page uses.
    pub(crate) fn ensure_activity_loaded(&mut self, cx: &mut Context<Self>) {
        if matches!(self.activity_top, Loadable::NotRequested) {
            self.load_activity(cx);
        }
    }

    /// Re-asks for the shown month even if it already loaded (D4): entering the My
    /// Activity page from the sidebar used to trust a load from however long ago.
    /// Unlike the lazy load above, this can find the field already `Ready` —
    /// `load_activity` only blanks it when it does not, so the old rows stay on screen
    /// while this one is in flight.
    pub(crate) fn refresh_activity(&mut self, cx: &mut Context<Self>) {
        self.load_activity(cx);
    }

    fn load_activity(&mut self, cx: &mut Context<Self>) {
        self.activity_generation += 1;
        let generation = self.activity_generation;
        if !matches!(self.activity_top, Loadable::Ready(_)) {
            self.activity_top = Loadable::Loading;
        }
        let history = self.services.history.clone();
        let period = self.activity_month().period();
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
                if shell.activity_generation == generation {
                    shell.activity_top = loaded;
                }
            },
        );
    }

    pub(crate) fn show_activity_month(&mut self, month: ActivityMonth, cx: &mut Context<Self>) {
        self.activity_month = Some(month);
        self.activity_top = Loadable::NotRequested;
        cx.notify();
    }

    /// True once the shown month is the month we are in: the "next month" step stops
    /// there rather than walking into empty future months.
    pub(crate) fn activity_is_current_month(&self) -> bool {
        self.activity_month().contains(self.now_unix())
    }
}
