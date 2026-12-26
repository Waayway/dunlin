use app_core::{PlayerState, QueueOrigin, Track};
use gpui::{
    AnyElement, Context, IntoElement, SharedString, Styled, Window, div, prelude::*, px, size,
};

use crate::app::AppShell;
use crate::components::status::empty_line;
use crate::components::track_list;
use crate::components::track_row::{RowPosition, TrackRowClick, TrackRowOptions, number_chars};
use crate::player_bar_state::PlayerBarAction;
use crate::queue_action::{QueueAction, UserQueueAction};
use crate::text::plural;
use crate::theme::Theme;
use crate::theme::type_scale::TypeScaleExt;

/// One item of the queue's single virtual list (see `queue_contents`'s doc): a section
/// heading or a track row, carrying just enough to build that one item without
/// rescanning `PlayerState` by position every time.
enum QueueSlot {
    NowPlayingHeading,
    NowPlayingRow,
    UserQueueHeading,
    UserQueueEmptyHint,
    /// Index into `PlayerState::user_queue`.
    UserQueueRow(usize),
    ContextHeading,
    /// A small sub-heading within the context section (phase 25/D18), right before the
    /// first context entry whose [`QueueOrigin`] is `Autoplay` — what a queue that ran
    /// out and kept going on its own looks like on screen.
    RecommendedHeading,
    /// Index into `PlayerState::queue` (not an offset from the split point — the
    /// move/remove actions address the full queue by this index).
    ContextRow(usize),
}

impl QueueSlot {
    fn height(&self, theme: &Theme) -> gpui::Pixels {
        match self {
            QueueSlot::NowPlayingHeading
            | QueueSlot::UserQueueHeading
            | QueueSlot::UserQueueEmptyHint
            | QueueSlot::ContextHeading
            | QueueSlot::RecommendedHeading => theme.list_heading_height,
            QueueSlot::NowPlayingRow | QueueSlot::UserQueueRow(_) | QueueSlot::ContextRow(_) => {
                theme.row_height
            }
        }
    }
}

/// The queue's slot plan, in display order: "Now playing" (one row), "Next in queue"
/// (the user's manual adds, always shown so its empty-state hint has somewhere to live),
/// then "Next from <context>" (the rest of the context the queue was started from —
/// omitted entirely once it has nothing left). Pure function of `state`, so it is cheap
/// to rebuild every render and unit-testable without a window.
fn queue_plan(state: &PlayerState) -> Vec<QueueSlot> {
    let mut items = Vec::new();
    if state.current_track().is_some() {
        items.push(QueueSlot::NowPlayingHeading);
        items.push(QueueSlot::NowPlayingRow);
    }

    items.push(QueueSlot::UserQueueHeading);
    if state.user_queue.is_empty() {
        items.push(QueueSlot::UserQueueEmptyHint);
    } else {
        items.extend((0..state.user_queue.len()).map(QueueSlot::UserQueueRow));
    }

    let split = state.queue_index.map_or(0, |index| index + 1);
    if split < state.queue.len() {
        items.push(QueueSlot::ContextHeading);
        // The first autoplay-origin entry still to come (phase 25/D18) — where the
        // "Recommended" sub-heading goes. `None` for a context that was never
        // extended, or whose extension has already fully played.
        let recommended_at = (split..state.queue.len())
            .find(|&index| state.queue_origin(index) == QueueOrigin::Autoplay);
        for index in split..state.queue.len() {
            if Some(index) == recommended_at {
                items.push(QueueSlot::RecommendedHeading);
            }
            items.push(QueueSlot::ContextRow(index));
        }
    }

    items
}

impl AppShell {
    /// The play queue: "Now playing" (one row), "Next in queue" (the user's manual
    /// "Play next"/"Add to queue" adds, FIFO), then "Next from <context>" (the rest of
    /// the album/playlist/etc. the queue was started from). Rows are the shared
    /// `track_row` component with a per-section 1-based position instead of the track's
    /// album track number, and the queue controls handed in as trailing elements — one
    /// track row in the app, not a copy per section.
    pub(crate) fn render_queue(
        &mut self,
        theme: &Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let count = self.latest_player_state.remaining_count();
        // Only with something in the queue to seed from: a radio built from nothing
        // would be TIDAL's charts, not this queue's station.
        let radio = self.latest_player_state.current_track().is_some().then(|| {
            self.queue_button(
                theme,
                "queue-start-radio",
                "Start radio",
                QueueButtonAction::StartRadio,
                cx,
            )
            .into_any_element()
        });
        let body = self.queue_contents(theme, window, cx);

        div()
            .flex()
            .flex_col()
            .size_full()
            .min_h(gpui::px(0.0))
            .p(theme.page_padding)
            .gap(theme.gap)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(theme.gap)
                    .child(div().text_color(theme.text).type_title1().child("Queue"))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(theme.gap)
                            .child(
                                div()
                                    .text_color(theme.text_muted)
                                    .type_caption()
                                    .numeric()
                                    .child(plural(count, "track")),
                            )
                            .children(radio),
                    ),
            )
            .child(div().flex_1().min_h(gpui::px(0.0)).child(body))
    }

    /// The queue's own body — "Nothing queued" or a single virtualized list covering
    /// every section — with no header, so the Now Playing view's Queue tab
    /// (`pages::now_playing::right`) can show exactly this without the "Queue"/
    /// track-count heading `render_queue` adds.
    ///
    /// One virtual list rather than three plain `.children(..)` sections: "Next from
    /// <context>" is exactly as long as the album/playlist the queue was started from
    /// (up to the same row counts `playlist`/`album` can reach), so it needed the same
    /// fix. The three sections' headings become fixed-height items of this same list
    /// (`QueueSlot`) instead of a sibling above a second, nested scroll area — the same
    /// "mixed header+list as one list" shape `components::track_list::virtual_list`'s
    /// doc describes for the playlist/album cover header.
    pub(crate) fn queue_contents(
        &mut self,
        theme: &Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if self.latest_player_state.current_track().is_none() {
            return empty_line(
                theme,
                "Nothing queued. Play an album or playlist to fill this.",
            )
            .into_any_element();
        }
        // Cloned once here rather than read through `self` inside the closure below:
        // `virtual_list`'s per-row callback is `'static` (gpui stores and calls it
        // later), so it needs to own what it captures. Cloning the `Arc` is a pointer
        // copy, not the deep clone `self.services.player.state()` used to be.
        let state = self.latest_player_state.clone();
        let plan = queue_plan(&state);
        let theme = *theme;
        let sizes = plan
            .iter()
            .map(|slot| size(px(0.0), slot.height(&theme)))
            .collect();

        track_list::virtual_list(
            SharedString::from("queue"),
            sizes,
            theme.gap_small,
            window,
            cx,
            move |this, index, _window, cx| this.queue_item(&theme, &state, &plan[index], cx),
        )
    }

    fn queue_item(
        &mut self,
        theme: &Theme,
        state: &PlayerState,
        slot: &QueueSlot,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match slot {
            QueueSlot::NowPlayingHeading => heading_row(theme, "Now playing", None),
            QueueSlot::NowPlayingRow => {
                let track = state
                    .current_track()
                    .expect("queue_plan only emits NowPlayingRow when a track is current");
                self.now_playing_row(theme, state, track, cx)
            }
            QueueSlot::UserQueueHeading => {
                let clear = (!state.user_queue.is_empty()).then(|| {
                    self.queue_button(
                        theme,
                        "user-queue-clear",
                        "Clear",
                        QueueButtonAction::User(UserQueueAction::Clear),
                        cx,
                    )
                    .into_any_element()
                });
                heading_row(theme, "Next in queue", clear)
            }
            QueueSlot::UserQueueEmptyHint => div()
                .h(theme.list_heading_height)
                .text_color(theme.text_muted)
                .type_body()
                .child("Use \"Add to queue\" on any track.")
                .into_any_element(),
            QueueSlot::UserQueueRow(index) => self.user_queue_row(theme, state, *index, cx),
            QueueSlot::ContextHeading => {
                let title = state
                    .context_title
                    .clone()
                    .unwrap_or_else(|| "this queue".to_string());
                let heading = if state.shuffle.is_on() {
                    format!("Next from {title} ({})", state.shuffle.label())
                } else {
                    format!("Next from {title}")
                };
                // The one place a reshuffle belongs: it re-orders exactly this list, and
                // the result is visible right where the button is.
                let reshuffle = state.shuffle.is_on().then(|| {
                    self.queue_button(
                        theme,
                        "context-reshuffle",
                        "Reshuffle",
                        QueueButtonAction::Player(PlayerBarAction::Reshuffle),
                        cx,
                    )
                    .into_any_element()
                });
                heading_row(theme, &heading, reshuffle)
            }
            // A small, token-styled sub-heading (phase 25/D18) — no "Clear"/reshuffle
            // control of its own, since it marks a point inside the context section
            // rather than a section the user can act on as a whole.
            QueueSlot::RecommendedHeading => div()
                .h(theme.list_heading_height)
                .flex()
                .items_center()
                .text_color(theme.text_muted)
                .type_caption()
                .child("Recommended")
                .into_any_element(),
            QueueSlot::ContextRow(index) => self.context_queue_row(theme, state, *index, cx),
        }
    }

    fn now_playing_row(
        &mut self,
        theme: &Theme,
        state: &PlayerState,
        track: &Track,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // Removing only makes sense for a context entry: a user-queue track that is
        // actually playing is not an entry left in any list any more.
        let remove = state
            .current_user_track
            .is_none()
            .then_some(state.queue_index)
            .flatten()
            .map(|index| {
                self.queue_button(
                    theme,
                    "queue-remove-current",
                    "✕",
                    QueueButtonAction::Context(QueueAction::Remove(index)),
                    cx,
                )
                .into_any_element()
            });
        // D-12: always three fixed-width slots (empty where a button does not apply),
        // so heart/quality/duration never shift depending on how many buttons a given
        // row happens to have — see `trailing_slots`'s doc.
        let trailing = trailing_slots(theme, [None, None, remove]);
        self.track_row_with(
            theme,
            track,
            TrackRowOptions {
                key: "now-playing".to_string(),
                click: TrackRowClick::JumpInQueue(state.queue_index.unwrap_or(0)),
                trailing,
                highlight: true,
                playing: true,
                position: RowPosition::Index(1),
                number_chars: number_chars(state.queue.len()),
                remove_from_playlist: None,
            },
            cx,
        )
        .into_any_element()
    }

    fn user_queue_row(
        &mut self,
        theme: &Theme,
        state: &PlayerState,
        index: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let track = &state.user_queue[index];
        let last = state.user_queue.len() - 1;
        let up = (index > 0).then(|| {
            self.queue_button(
                theme,
                &format!("user-queue-up-{index}"),
                "↑",
                QueueButtonAction::User(UserQueueAction::MoveUp(index)),
                cx,
            )
            .into_any_element()
        });
        let down = (index < last).then(|| {
            self.queue_button(
                theme,
                &format!("user-queue-down-{index}"),
                "↓",
                QueueButtonAction::User(UserQueueAction::MoveDown(index)),
                cx,
            )
            .into_any_element()
        });
        let remove = self
            .queue_button(
                theme,
                &format!("user-queue-remove-{index}"),
                "✕",
                QueueButtonAction::User(UserQueueAction::Remove(index)),
                cx,
            )
            .into_any_element();
        let trailing = trailing_slots(theme, [up, down, Some(remove)]);
        self.track_row_with(
            theme,
            track,
            TrackRowOptions {
                key: format!("user-queue-{index}-{}", track.id),
                click: TrackRowClick::JumpInUserQueue(index),
                trailing,
                highlight: false,
                playing: false,
                position: RowPosition::Index(index + 1),
                number_chars: number_chars(state.user_queue.len()),
                remove_from_playlist: None,
            },
            cx,
        )
        .into_any_element()
    }

    fn context_queue_row(
        &mut self,
        theme: &Theme,
        state: &PlayerState,
        index: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let track = &state.queue[index];
        let split = state.queue_index.map_or(0, |i| i + 1);
        let position = index - split;
        let last = state.queue.len() - 1 - split;
        let up = (position > 0).then(|| {
            self.queue_button(
                theme,
                &format!("queue-up-{index}"),
                "↑",
                QueueButtonAction::Context(QueueAction::MoveUp(index)),
                cx,
            )
            .into_any_element()
        });
        let down = (position < last).then(|| {
            self.queue_button(
                theme,
                &format!("queue-down-{index}"),
                "↓",
                QueueButtonAction::Context(QueueAction::MoveDown(index)),
                cx,
            )
            .into_any_element()
        });
        let remove = self
            .queue_button(
                theme,
                &format!("queue-remove-{index}"),
                "✕",
                QueueButtonAction::Context(QueueAction::Remove(index)),
                cx,
            )
            .into_any_element();
        let trailing = trailing_slots(theme, [up, down, Some(remove)]);
        self.track_row_with(
            theme,
            track,
            TrackRowOptions {
                // The same track can sit in the context twice, so the row key has to
                // carry the position, not just the track id.
                key: format!("queue-{index}-{}", track.id),
                click: TrackRowClick::JumpInQueue(index),
                trailing,
                highlight: false,
                playing: false,
                position: RowPosition::Index(position + 1),
                number_chars: number_chars(state.queue.len()),
                remove_from_playlist: None,
            },
            cx,
        )
        .into_any_element()
    }

    /// One small queue control (move, remove, clear), all dispatching through the same
    /// non-blocking background path the player bar's buttons use.
    fn queue_button(
        &mut self,
        theme: &Theme,
        id: &str,
        label: &'static str,
        action: QueueButtonAction,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        div()
            .id(SharedString::from(id.to_string()))
            .px(theme.gap_small)
            .rounded(theme.radius_small)
            .cursor_pointer()
            .bg(theme.surface_active)
            .text_color(theme.text)
            .hover(|row| row.bg(theme.surface_hover))
            .on_click(cx.listener(move |this, _event, _window, cx| {
                // Without this the row underneath would also fire and jump the queue.
                cx.stop_propagation();
                match action {
                    QueueButtonAction::Context(action) => this.dispatch_queue_action(action, cx),
                    QueueButtonAction::User(action) => this.dispatch_user_queue_action(action, cx),
                    QueueButtonAction::Player(action) => this.dispatch_player_action(action, cx),
                    QueueButtonAction::StartRadio => this.start_radio(cx),
                }
            }))
            .child(label)
    }
}

/// D-12: always exactly `N` fixed-`row_icon_button_width` slots, empty wherever a row's
/// own up/down/remove does not apply — before this every row's `trailing` was just
/// however many buttons applied (0 to 3), which changed the *total* width `track_row`'s
/// flexible title column was computed against, so a row's favorite/quality/duration
/// columns (fixed width, placed right after that flexible title) landed at a different
/// x depending on how many trailing buttons its neighbour above or below happened to
/// have. Fixing the slot count, not just each slot's own width, is what keeps those
/// columns aligned down the whole list.
fn trailing_slots<const N: usize>(
    theme: &Theme,
    buttons: [Option<AnyElement>; N],
) -> Vec<AnyElement> {
    buttons
        .into_iter()
        .map(|button| {
            div()
                .w(theme.row_icon_button_width)
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .children(button)
                .into_any_element()
        })
        .collect()
}

/// A section heading item: a muted label, filling `theme.list_heading_height`, with an
/// optional trailing control ("Clear", for the user queue).
fn heading_row(
    theme: &Theme,
    label: impl Into<SharedString>,
    trailing: Option<AnyElement>,
) -> AnyElement {
    div()
        .h(theme.list_heading_height)
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(theme.gap)
        .child(
            div()
                .text_color(theme.text_muted)
                .type_title2()
                .child(label.into()),
        )
        .children(trailing)
        .into_any_element()
}

/// Lets `queue_button` take either section's action type — or a player-bar action, for
/// the reshuffle button, which is a transport mode change rather than a queue edit, or
/// "Start radio", which is neither — without four near-identical methods.
#[derive(Clone, Copy)]
enum QueueButtonAction {
    Context(QueueAction),
    User(UserQueueAction),
    Player(PlayerBarAction),
    /// Extend the queue with a station seeded from it (`radio_action`).
    StartRadio,
}

impl From<QueueAction> for QueueButtonAction {
    fn from(action: QueueAction) -> Self {
        Self::Context(action)
    }
}

impl From<UserQueueAction> for QueueButtonAction {
    fn from(action: UserQueueAction) -> Self {
        Self::User(action)
    }
}

#[cfg(test)]
mod tests {
    use app_core::{PlayContext, RepeatMode};

    use super::*;

    fn track(id: &str) -> Track {
        app_fakes::build_tracks()
            .into_iter()
            .find(|t| t.id.as_str() == id)
            .unwrap_or_else(|| app_fakes::build_tracks().remove(0))
    }

    fn base_state() -> PlayerState {
        PlayerState {
            queue: Vec::new(),
            queue_origins: Vec::new(),
            queue_index: None,
            user_queue: Vec::new(),
            current_user_track: None,
            status: app_core::PlaybackStatus::Stopped,
            position: Default::default(),
            volume: 1.0,
            speed: app_core::PlaybackSpeed::NORMAL,
            quality: app_core::Quality::Lossless,
            stream: None,
            buffering: false,
            error: None,
            shuffle: app_core::ShuffleMode::Off,
            repeat: RepeatMode::Off,
            context: PlayContext::None,
            context_title: None,
            current_output: None,
        }
    }

    #[test]
    fn nothing_playing_has_no_now_playing_slot() {
        let plan = queue_plan(&base_state());
        assert!(matches!(plan[0], QueueSlot::UserQueueHeading));
    }

    #[test]
    fn a_playing_track_with_an_empty_queue_is_just_now_playing_and_the_empty_hint() {
        let mut state = base_state();
        state.queue = vec![track("track-amber-static-01")];
        state.queue_index = Some(0);
        let plan = queue_plan(&state);
        assert!(matches!(plan[0], QueueSlot::NowPlayingHeading));
        assert!(matches!(plan[1], QueueSlot::NowPlayingRow));
        assert!(matches!(plan[2], QueueSlot::UserQueueHeading));
        assert!(matches!(plan[3], QueueSlot::UserQueueEmptyHint));
        assert_eq!(plan.len(), 4);
    }

    #[test]
    fn the_context_section_is_omitted_once_it_has_nothing_left() {
        let mut state = base_state();
        state.queue = vec![track("track-amber-static-01")];
        state.queue_index = Some(0);
        let plan = queue_plan(&state);
        assert!(
            !plan
                .iter()
                .any(|slot| matches!(slot, QueueSlot::ContextHeading))
        );
    }

    #[test]
    fn every_remaining_context_track_gets_its_own_row() {
        let tracks = app_fakes::build_tracks();
        let mut state = base_state();
        state.queue = tracks[..5].to_vec();
        state.queue_index = Some(0);
        let plan = queue_plan(&state);
        let context_rows: Vec<usize> = plan
            .iter()
            .filter_map(|slot| match slot {
                QueueSlot::ContextRow(index) => Some(*index),
                _ => None,
            })
            .collect();
        assert_eq!(context_rows, vec![1, 2, 3, 4]);
    }

    #[test]
    fn user_queue_rows_are_indexed_in_order() {
        let tracks = app_fakes::build_tracks();
        let mut state = base_state();
        state.queue = vec![tracks[0].clone()];
        state.queue_index = Some(0);
        state.user_queue = tracks[1..3].to_vec();
        let plan = queue_plan(&state);
        let user_rows: Vec<usize> = plan
            .iter()
            .filter_map(|slot| match slot {
                QueueSlot::UserQueueRow(index) => Some(*index),
                _ => None,
            })
            .collect();
        assert_eq!(user_rows, vec![0, 1]);
    }

    #[test]
    fn a_context_with_no_autoplay_tracks_has_no_recommended_heading() {
        let tracks = app_fakes::build_tracks();
        let mut state = base_state();
        state.queue = tracks[..3].to_vec();
        state.queue_origins = vec![QueueOrigin::Context; 3];
        state.queue_index = Some(0);
        let plan = queue_plan(&state);
        assert!(
            !plan
                .iter()
                .any(|slot| matches!(slot, QueueSlot::RecommendedHeading))
        );
    }

    #[test]
    fn a_recommended_heading_sits_right_before_the_first_autoplay_track() {
        let tracks = app_fakes::build_tracks();
        let mut state = base_state();
        state.queue = tracks[..4].to_vec();
        state.queue_origins = vec![
            QueueOrigin::Context,
            QueueOrigin::Context,
            QueueOrigin::Autoplay,
            QueueOrigin::Autoplay,
        ];
        state.queue_index = Some(0);
        let plan = queue_plan(&state);
        let heading_at = plan
            .iter()
            .position(|slot| matches!(slot, QueueSlot::RecommendedHeading))
            .expect("a recommended heading should be present");
        assert!(matches!(plan[heading_at + 1], QueueSlot::ContextRow(2)));
        assert!(
            !plan[..heading_at]
                .iter()
                .any(|slot| matches!(slot, QueueSlot::ContextRow(2) | QueueSlot::ContextRow(3))),
            "the autoplay rows must come after their heading, not before it"
        );
    }

    #[test]
    fn slot_heights_split_headings_from_rows() {
        let theme = Theme::dark();
        assert_eq!(
            QueueSlot::NowPlayingHeading.height(&theme),
            theme.list_heading_height
        );
        assert_eq!(QueueSlot::NowPlayingRow.height(&theme), theme.row_height);
    }
}

/// F-9: `render_queue` and `queue_contents` used to call `Player::state()` — a deep
/// clone of the whole queue — once each, on every repaint. These prove that with a
/// queue too large to afford that more than once, re-rendering the page does not call
/// it again.
#[cfg(test)]
mod shell_tests {
    use std::sync::Arc;

    use app_core::{
        AlbumId, ArtistId, PlayContext, Player, Quality, Track, TrackDuration, TrackId,
    };
    use app_fakes::FakePlayer;
    use app_settings::{MemoryStore, SettingsHub};
    use gpui::base::Root;
    use gpui::{AppContext as _, Entity, TestAppContext, WindowAppearance};

    use crate::app::AppShell;
    use crate::nav::NavAction;

    const QUEUE_LEN: usize = 10_000;

    fn many_tracks(count: usize) -> Vec<Track> {
        (0..count)
            .map(|index| Track {
                meta: Default::default(),
                id: TrackId::new(format!("perf-track-{index}")),
                title: format!("Track {index}"),
                artist_id: ArtistId::new("perf-artist"),
                artist_name: "Perf Artist".to_string(),
                album_id: AlbumId::new("perf-album"),
                album_title: "Perf Album".to_string(),
                track_number: 1,
                disc_number: 1,
                duration: TrackDuration::from_secs(200),
                quality: Quality::Lossless,
                explicit: false,
                ai: false,
                cover: None,
            })
            .collect()
    }

    fn shell(cx: &mut TestAppContext, player: Arc<FakePlayer>) -> Entity<AppShell> {
        cx.update(|cx| {
            gpui::init(cx);
            crate::theme::set_theme(cx, crate::theme::Theme::dark());
        });
        let mut services = app_fakes::services();
        services.player = player;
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

    #[gpui::test]
    async fn rendering_a_ten_thousand_track_queue_repeatedly_does_not_call_state_again(
        cx: &mut TestAppContext,
    ) {
        let player = Arc::new(FakePlayer::new());
        pollster::block_on(player.load_queue(
            many_tracks(QUEUE_LEN),
            0,
            PlayContext::None,
            String::new(),
        ))
        .unwrap();

        let shell = shell(cx, player.clone());
        shell.update(cx, |shell, cx| shell.navigate(NavAction::GoQueue, cx));
        cx.run_until_parked();
        let after_first_render = player.state_calls();

        for _ in 0..5 {
            shell.update(cx, |_shell, cx| cx.notify());
            cx.run_until_parked();
        }

        assert_eq!(
            player.state_calls(),
            after_first_render,
            "re-rendering the 10 000-track queue page must not deep-clone it again"
        );
    }
}
