use std::time::{Duration, Instant};

use app_core::volume::gain_to_position;
use app_core::{BoxFuture, PlayerState, TrackDuration};
use app_queue::{SleepAction, SleepMode, SleepTick};
use gpui::Context;

use crate::app::AppShell;
use crate::player_bar_state::PlayerBarAction;

/// How often the timer is polled while it counts down: once a second, which is what the
/// readout needs and no more. The countdown is wall-clock, not tick-counted
/// (`SleepTimer` compares instants), so a late or dropped tick cannot make it drift.
const COUNT_TICK: Duration = Duration::from_secs(1);

/// ...and how often inside the final fade: five times a second, so the ramp down from
/// the default -18 dB to silence moves in steps of under a dB rather than audible jumps.
const FADE_TICK: Duration = Duration::from_millis(200);

/// The sleep timer's side of the shell: arming it, cancelling it, and the ticker loop
/// that carries out whatever `app_queue::SleepTimer` asks for.
///
/// Nothing here decides anything — the timer is the state machine, this is the driver
/// that gives it the time, reads the player and puts its [`SleepAction`] into effect.
impl AppShell {
    /// Arms (or re-arms) the timer from the sleep menu, and starts the ticker.
    pub(crate) fn arm_sleep_timer(&mut self, mode: SleepMode, cx: &mut Context<Self>) {
        let restore = self.sleep.arm(mode, Instant::now());
        self.restore_sleep_volume(restore, cx);
        self.spawn_sleep_ticker(cx);
        cx.notify();
    }

    /// The menu's "Off" row.
    pub(crate) fn cancel_sleep_timer(&mut self, cx: &mut Context<Self>) {
        let restore = self.sleep.cancel();
        self.stop_sleep_ticker();
        self.restore_sleep_volume(restore, cx);
        cx.notify();
    }

    /// The user pressed play themselves (`dispatch_player_action`'s `Play` intent).
    /// Only a fade in progress is cancelled by it — see `SleepTimer::on_manual_play`.
    pub(crate) fn sleep_timer_manual_play(&mut self, cx: &mut Context<Self>) {
        if let Some(position) = self.sleep.on_manual_play() {
            self.stop_sleep_ticker();
            self.restore_sleep_volume(Some(position), cx);
            cx.notify();
        }
    }

    /// How long the armed timer has left, for the button's tooltip and the readout.
    pub(crate) fn sleep_remaining(&self) -> Option<Duration> {
        self.sleep.remaining(self.sleep_tick())
    }

    /// What the timer needs to know about the world right now: the time, how much of the
    /// current track is left, and where the volume slider sits (the player's own linear
    /// gain, converted on the one curve the whole app shares).
    fn sleep_tick(&self) -> SleepTick {
        let state = self.services.player.state();
        SleepTick {
            now: Instant::now(),
            track_remaining: track_remaining(&state),
            volume_position: gain_to_position(state.volume),
        }
    }

    /// Polls the timer once and carries out what it asks for, returning how long to wait
    /// before the next poll — `None` once there is nothing left to tick for.
    fn tick_sleep_timer(&mut self, cx: &mut Context<Self>) -> Option<Duration> {
        match self.sleep.poll(self.sleep_tick()) {
            SleepAction::Idle => None,
            SleepAction::Counting { restore, .. } => {
                self.restore_sleep_volume(restore, cx);
                // The whole shell re-renders on the player's own position ticks anyway,
                // but a paused player sends none and the readout still has to count down.
                cx.notify();
                Some(COUNT_TICK)
            }
            SleepAction::Fade { position, .. } => {
                // `SetVolume` tells the player and nothing else: unlike the slider's own
                // `set_volume_position`, the fade must not overwrite the *saved* volume,
                // or a sleep would leave the app silent the next morning.
                self.dispatch_player_action(PlayerBarAction::SetVolume(position), cx);
                cx.notify();
                Some(FADE_TICK)
            }
            SleepAction::Expired { restore } => {
                self.sleep_expired(restore, cx);
                None
            }
        }
    }

    /// Time is up: pause, then put the volume back where the fade found it — in that
    /// order and in one step list, so the restored level is never briefly audible.
    fn sleep_expired(&mut self, restore: Option<f32>, cx: &mut Context<Self>) {
        let player = self.services.player.clone();
        let gain = restore.map(app_core::volume::position_to_gain);
        let step: BoxFuture<'static, ()> = Box::pin(async move {
            let _ = player.pause().await;
            if let Some(gain) = gain {
                let _ = player.set_volume(gain).await;
            }
        });
        self.run_background_steps(vec![step], cx);
        cx.notify();
    }

    fn restore_sleep_volume(&mut self, restore: Option<f32>, cx: &mut Context<Self>) {
        if let Some(position) = restore {
            self.dispatch_player_action(PlayerBarAction::SetVolume(position), cx);
        }
    }

    /// Starts the poll loop, and ends any loop already running: `sleep_generation` is
    /// the same guard the debounced volume and settings saves use, so re-arming never
    /// leaves two loops ticking the one timer.
    fn spawn_sleep_ticker(&mut self, cx: &mut Context<Self>) {
        self.sleep_generation += 1;
        let generation = self.sleep_generation;
        cx.spawn(async move |this, cx| {
            loop {
                let next = this.update(cx, |shell, cx| {
                    (shell.sleep_generation == generation)
                        .then(|| shell.tick_sleep_timer(cx))
                        .flatten()
                });
                match next {
                    Ok(Some(interval)) => cx.background_executor().timer(interval).await,
                    // The shell is gone, this loop was replaced, or the timer is done.
                    Ok(None) | Err(_) => return,
                }
            }
        })
        .detach();
    }

    fn stop_sleep_ticker(&mut self) {
        self.sleep_generation += 1;
    }
}

/// How long, **on the clock**, the current track still has to play — or `None` with
/// nothing playing at all, which is what tells an end-of-track timer there is no track
/// left to wait for. A paused player keeps its position, so an end-of-track timer waits
/// rather than firing.
///
/// The player's position and the track's duration are both *track* time; the sleep timer
/// is wall-clock throughout (a countdown compares instants, and its final fade is ten
/// real seconds), so the playback speed divides here. At 2x a track with 20 seconds left
/// ends in 10, and the fade therefore starts at the right moment rather than half way
/// through it.
fn track_remaining(state: &PlayerState) -> Option<Duration> {
    let track = state.current_track()?;
    let remaining = track
        .duration
        .as_std()
        .saturating_sub(state.position.as_std());
    Some(remaining.div_f64(state.speed.as_f64()))
}

/// `m:ss`, the same shape (and the same `TrackDuration` formatter) as the player bar's
/// position and duration labels.
pub(crate) fn clock_label(remaining: Duration) -> String {
    TrackDuration::from(remaining).to_string()
}

/// The sleep button's tooltip: what the timer is waiting for and how long is left.
pub(crate) fn sleep_label(mode: Option<SleepMode>, remaining: Option<Duration>) -> String {
    match (mode, remaining) {
        (None, _) => "Sleep timer".to_string(),
        (Some(SleepMode::EndOfTrack), Some(remaining)) => {
            format!(
                "Sleep at the end of this track ({})",
                clock_label(remaining)
            )
        }
        (Some(SleepMode::EndOfTrack), None) => "Sleep at the end of this track".to_string(),
        (Some(SleepMode::After(_)), Some(remaining)) => {
            format!("Sleep in {}", clock_label(remaining))
        }
        // An armed countdown always has a remaining time; this is only reachable if one
        // is read between `arm` and the first tick of a timer with no deadline at all.
        (Some(SleepMode::After(_)), None) => "Sleep timer".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use app_core::{AlbumId, ArtistId, PlaybackStatus, Quality, Track, TrackId, TrackMeta};

    use super::*;

    fn track(duration_secs: u64) -> Track {
        Track {
            id: TrackId::new("t1"),
            title: "Static Bloom".to_string(),
            artist_id: ArtistId::new("a1"),
            artist_name: "Nova Fenwick".to_string(),
            album_id: AlbumId::new("al1"),
            album_title: "Amber Static".to_string(),
            track_number: 1,
            disc_number: 1,
            duration: TrackDuration::from_secs(duration_secs),
            quality: Quality::Lossless,
            explicit: false,
            ai: false,
            cover: None,
            meta: TrackMeta::default(),
        }
    }

    #[test]
    fn the_track_s_remaining_time_is_its_duration_less_the_position() {
        let state = PlayerState {
            queue: vec![track(200)],
            queue_index: Some(0),
            position: TrackDuration::from_secs(190),
            status: PlaybackStatus::Playing,
            ..PlayerState::default()
        };
        assert_eq!(track_remaining(&state), Some(Duration::from_secs(10)));
    }

    /// The timer is wall-clock, so a sped-up track runs out sooner: 20 seconds of track
    /// left at 2x is 10 seconds of the listener's time, and 5 at half speed is 10 again.
    /// This is what puts the final fade in the right place at any speed.
    #[test]
    fn the_remaining_time_is_wall_clock_so_the_speed_divides_it() {
        let state = |speed, position| PlayerState {
            queue: vec![track(200)],
            queue_index: Some(0),
            position: TrackDuration::from_secs(position),
            status: PlaybackStatus::Playing,
            speed,
            ..PlayerState::default()
        };
        assert_eq!(
            track_remaining(&state(app_core::PlaybackSpeed::MAX, 180)),
            Some(Duration::from_secs(10)),
            "20 track seconds at 2x are 10 on the clock"
        );
        assert_eq!(
            track_remaining(&state(app_core::PlaybackSpeed::MIN, 195)),
            Some(Duration::from_secs(10)),
            "5 track seconds at 0.5x are 10 on the clock"
        );
        assert_eq!(
            track_remaining(&state(app_core::PlaybackSpeed::NORMAL, 190)),
            Some(Duration::from_secs(10))
        );
    }

    #[test]
    fn a_position_past_the_end_reads_as_no_time_left_rather_than_underflowing() {
        let state = PlayerState {
            queue: vec![track(200)],
            queue_index: Some(0),
            position: TrackDuration::from_secs(500),
            ..PlayerState::default()
        };
        assert_eq!(track_remaining(&state), Some(Duration::ZERO));
    }

    #[test]
    fn nothing_playing_has_no_end_of_track_to_wait_for() {
        assert_eq!(track_remaining(&PlayerState::default()), None);
    }

    #[test]
    fn the_label_names_what_the_timer_is_waiting_for() {
        assert_eq!(sleep_label(None, None), "Sleep timer");
        assert_eq!(
            sleep_label(
                Some(SleepMode::After(Duration::from_secs(30 * 60))),
                Some(Duration::from_secs(29 * 60 + 5))
            ),
            "Sleep in 29:05"
        );
        assert_eq!(
            sleep_label(Some(SleepMode::EndOfTrack), Some(Duration::from_secs(73))),
            "Sleep at the end of this track (1:13)"
        );
        assert_eq!(
            sleep_label(Some(SleepMode::EndOfTrack), None),
            "Sleep at the end of this track"
        );
    }

    #[test]
    fn the_readout_is_the_same_minutes_and_seconds_shape_as_the_player_bar() {
        assert_eq!(clock_label(Duration::from_secs(9)), "0:09");
        // One hour reads as `1:00:00` now that every duration uses the shared hour-aware
        // format (the same one the phone shows), instead of the old `60:00`.
        assert_eq!(clock_label(Duration::from_secs(60 * 60)), "1:00:00");
    }
}
