use app_actions::{ActionArg, ActionId, Invocation};
use app_core::volume::STEP;
use gpui::{Context, Focusable, Window};

use crate::app::AppShell;
use crate::nav::NavAction;
use crate::player_bar_state::PlayerBarAction;

impl AppShell {
    /// Runs one registry action by id, for a caller outside this crate.
    ///
    /// The macOS application menu is the one such caller: its items are gpui `Action`s
    /// dispatched by the OS menu bar, not keystrokes this shell's `on_key_down` ever
    /// sees, so it needs a door into the same `run_action` the keyboard and the palette
    /// use rather than a second implementation of "open Settings".
    pub fn run_action_by_id(&mut self, id: ActionId, window: &mut Window, cx: &mut Context<Self>) {
        self.run_action(Invocation::new(id), window, cx);
    }

    /// Carries out one [`Invocation`]: the single place an `app-actions` id becomes a
    /// call on this shell.
    ///
    /// Every arm delegates to the method the button or menu for that action already
    /// calls — `dispatch_player_action`, `navigate`, `edit_settings`, `arm_sleep_timer`,
    /// `start_radio`. Nothing new happens here, which is the point: the keyboard, the
    /// palette and (later) the mobile menus all reach the same code the mouse does.
    ///
    /// The `match` is exhaustive over [`ActionId`], so an action added to the registry
    /// cannot be left without a shell that runs it.
    pub(crate) fn run_action(
        &mut self,
        invocation: Invocation,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let arg = invocation.arg;
        match invocation.id {
            ActionId::PlayPause => {
                self.dispatch_player_action(PlayerBarAction::TogglePlayPause, cx)
            }
            ActionId::Next => self.dispatch_player_action(PlayerBarAction::Next, cx),
            ActionId::Previous => self.dispatch_player_action(PlayerBarAction::Previous, cx),
            ActionId::SeekForward => {
                self.dispatch_player_action(PlayerBarAction::SeekBy(SEEK_STEP_SECS), cx)
            }
            ActionId::SeekBackward => {
                self.dispatch_player_action(PlayerBarAction::SeekBy(-SEEK_STEP_SECS), cx)
            }
            ActionId::VolumeUp => self.nudge_volume(STEP, cx),
            ActionId::VolumeDown => self.nudge_volume(-STEP, cx),
            ActionId::ToggleMute => self.toggle_mute(cx),
            ActionId::SetShuffle => {
                if let ActionArg::Shuffle(mode) = arg {
                    self.dispatch_player_action(PlayerBarAction::SetShuffle(mode), cx);
                }
            }
            ActionId::CycleShuffle => {
                self.dispatch_player_action(PlayerBarAction::CycleShuffle, cx)
            }
            ActionId::Reshuffle => self.dispatch_player_action(PlayerBarAction::Reshuffle, cx),
            ActionId::SetRepeat => {
                if let ActionArg::Repeat(mode) = arg {
                    self.dispatch_player_action(PlayerBarAction::SetRepeat(mode), cx);
                }
            }
            ActionId::CycleRepeat => self.dispatch_player_action(PlayerBarAction::CycleRepeat, cx),
            ActionId::SetSpeed => {
                if let ActionArg::Speed(speed) = arg {
                    self.dispatch_player_action(PlayerBarAction::SetSpeed(speed), cx);
                }
            }
            ActionId::SetSleepTimer => match arg {
                ActionArg::Sleep(Some(mode)) => self.arm_sleep_timer(mode, cx),
                ActionArg::Sleep(None) => self.cancel_sleep_timer(cx),
                _ => {}
            },
            ActionId::SetCrossfade => {
                if let ActionArg::Crossfade(secs) = arg {
                    self.edit_settings(|settings| settings.crossfade_secs = secs, cx);
                }
            }
            ActionId::StartRadio => self.start_radio(cx),

            ActionId::GoHome => self.navigate(NavAction::GoHome, cx),
            // The one action with a second half: going to search also puts the cursor in
            // the box, which is what Ctrl+F has always done.
            ActionId::GoSearch => {
                self.navigate(NavAction::GoSearch, cx);
                self.inputs
                    .search
                    .read(cx)
                    .focus_handle(cx)
                    .focus(window, cx);
            }
            ActionId::GoCollection => self.navigate(NavAction::GoCollection, cx),
            ActionId::GoQueue => self.navigate(NavAction::GoQueue, cx),
            // Both of these toggle: the second press is a `Back`, which is why they go
            // through their own method rather than straight to `navigate`.
            ActionId::GoLyrics => self.toggle_lyrics(cx),
            ActionId::GoHistory => self.navigate(NavAction::GoHistory, cx),
            ActionId::GoActivity => self.navigate(NavAction::GoActivity, cx),
            ActionId::GoSettings => self.navigate(NavAction::GoSettings, cx),
            ActionId::NavBack => self.navigate(NavAction::Back, cx),
            ActionId::NavForward => self.navigate(NavAction::Forward, cx),

            ActionId::ToggleNowPlaying => self.toggle_now_playing(cx),
            ActionId::ToggleFullscreen => window.toggle_fullscreen(),
            ActionId::OpenCommandPalette => self.toggle_palette(window, cx),

            ActionId::SortTrackList => {
                if let (ActionArg::Sort(sort), Some((list, _))) = (arg, self.sort_target()) {
                    self.set_track_sort(list, sort, cx);
                }
            }
            ActionId::ToggleAiTracks => self.edit_settings(
                |settings| settings.allow_ai_tracks = !settings.allow_ai_tracks,
                cx,
            ),
            ActionId::SetEqualizerPreset => {
                if let ActionArg::EqualizerPreset(preset) = arg {
                    self.edit_settings(
                        |settings| {
                            settings.equalizer = settings.equalizer.clone().with_preset(preset)
                        },
                        cx,
                    );
                }
            }
            ActionId::SetTheme => {
                if let ActionArg::Theme(choice) = arg {
                    self.edit_settings(|settings| settings.theme = choice, cx);
                }
            }
        }
    }
}

/// How far the seek actions move, in seconds — the step the Left/Right arrows have
/// always used.
const SEEK_STEP_SECS: i64 = 5;
