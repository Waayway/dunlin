use std::time::{Duration, Instant};

use app_core::volume::{DEFAULT_POSITION, FLOOR_DB, gain_to_db, position_to_db};

use super::{FADE, SleepAction, SleepMode, SleepTick, SleepTimer, fade_gain, fade_position};

/// The fake clock: one base instant plus an offset per tick. Nothing in this file waits
/// for anything — a "two hour" countdown is two `at()` calls apart.
struct FakeClock {
    base: Instant,
}

impl FakeClock {
    fn new() -> Self {
        Self {
            base: Instant::now(),
        }
    }

    fn at(&self, secs: u64) -> Instant {
        self.base + Duration::from_secs(secs)
    }
}

/// A tick with a track still playing for `track_remaining` seconds, at the default
/// slider position.
fn tick_at(clock: &FakeClock, secs: u64, track_remaining: Option<u64>) -> SleepTick {
    SleepTick {
        now: clock.at(secs),
        track_remaining: track_remaining.map(Duration::from_secs),
        volume_position: DEFAULT_POSITION,
    }
}

const HALF_HOUR: SleepMode = SleepMode::After(Duration::from_secs(30 * 60));

#[test]
fn an_unarmed_timer_is_idle_and_has_nothing_to_report() {
    let clock = FakeClock::new();
    let mut timer = SleepTimer::new();
    assert!(!timer.is_armed());
    assert_eq!(timer.mode(), None);
    assert_eq!(timer.remaining(tick_at(&clock, 0, Some(100))), None);
    assert_eq!(timer.poll(tick_at(&clock, 0, Some(100))), SleepAction::Idle);
    assert_eq!(timer.cancel(), None);
}

#[test]
fn a_countdown_reports_the_time_left_and_leaves_the_volume_alone() {
    let clock = FakeClock::new();
    let mut timer = SleepTimer::new();
    assert_eq!(timer.arm(HALF_HOUR, clock.at(0)), None);
    assert_eq!(timer.mode(), Some(HALF_HOUR));

    assert_eq!(
        timer.poll(tick_at(&clock, 0, Some(100))),
        SleepAction::Counting {
            remaining: Duration::from_secs(30 * 60),
            restore: None,
        }
    );
    assert_eq!(
        timer.remaining(tick_at(&clock, 10 * 60, Some(100))),
        Some(Duration::from_secs(20 * 60))
    );
    assert_eq!(
        timer.poll(tick_at(&clock, 29 * 60, Some(100))),
        SleepAction::Counting {
            remaining: Duration::from_secs(60),
            restore: None,
        }
    );
    assert!(timer.is_armed(), "a countdown mid-flight stays armed");
}

#[test]
fn the_fade_opens_in_the_final_ten_seconds_and_walks_down_to_silence() {
    let clock = FakeClock::new();
    let mut timer = SleepTimer::new();
    timer.arm(SleepMode::After(Duration::from_secs(60)), clock.at(0));

    // One second before the window opens: still a plain countdown.
    assert!(matches!(
        timer.poll(tick_at(&clock, 49, Some(300))),
        SleepAction::Counting { .. }
    ));

    // The window opens at exactly ten seconds left, and starts from where the slider is.
    let SleepAction::Fade { position, .. } = timer.poll(tick_at(&clock, 50, Some(300))) else {
        panic!("ten seconds left is inside the fade");
    };
    assert!((position - DEFAULT_POSITION).abs() < 1e-6);

    // Monotone down, never above where it started, ending at exact silence.
    let mut previous = position;
    for second in 51..=59 {
        let SleepAction::Fade { position, .. } = timer.poll(tick_at(&clock, second, Some(300)))
        else {
            panic!("second {second} is inside the fade");
        };
        assert!(
            position < previous && position <= DEFAULT_POSITION,
            "the fade only ever goes down: {position} after {previous}"
        );
        previous = position;
    }
    assert!(matches!(
        timer.poll(tick_at(&clock, 60, Some(300))),
        SleepAction::Expired { .. }
    ));
}

#[test]
fn the_fade_is_a_straight_line_in_db_down_to_the_floor() {
    // Halfway through the fade is halfway between the slider's own dB value and the
    // -60 dB floor — the volume curve's "equal distance is equal dB" property, which is
    // the whole reason the fade scales the slider position rather than the gain.
    let base_db = position_to_db(DEFAULT_POSITION).expect("the default is audible");
    let half = gain_to_db(fade_gain(DEFAULT_POSITION, FADE / 2)).expect("half fade is audible");
    assert!(
        (half - (base_db + FLOOR_DB) / 2.0).abs() < 1e-3,
        "{half} dB is not halfway between {base_db} and {FLOOR_DB}"
    );

    // And the far end is true silence, not a faint -60 dB tail.
    assert_eq!(fade_position(DEFAULT_POSITION, Duration::ZERO), 0.0);
    assert_eq!(fade_gain(DEFAULT_POSITION, Duration::ZERO), 0.0);
    assert_eq!(
        gain_to_db(fade_gain(DEFAULT_POSITION, Duration::ZERO)),
        None
    );

    // Before the window opens nothing is faded at all, at any slider position.
    for position in [0.0, 0.25, DEFAULT_POSITION, 1.0] {
        assert_eq!(fade_position(position, FADE), position);
        assert_eq!(fade_position(position, Duration::from_secs(600)), position);
    }
}

#[test]
fn expiry_disarms_the_timer_and_hands_back_the_volume_it_pulled_down() {
    let clock = FakeClock::new();
    let mut timer = SleepTimer::new();
    timer.arm(SleepMode::After(Duration::from_secs(30)), clock.at(0));
    // One tick inside the fade, so the timer has moved the volume...
    assert!(matches!(
        timer.poll(tick_at(&clock, 25, Some(300))),
        SleepAction::Fade { .. }
    ));
    // ...and expiry puts it back where it was.
    assert_eq!(
        timer.poll(tick_at(&clock, 30, Some(300))),
        SleepAction::Expired {
            restore: Some(DEFAULT_POSITION)
        }
    );
    assert!(!timer.is_armed(), "an expired timer disarms itself");
    assert_eq!(
        timer.poll(tick_at(&clock, 31, Some(300))),
        SleepAction::Idle,
        "expiry is reported once"
    );
}

#[test]
fn a_timer_that_never_reached_its_fade_has_no_volume_to_restore() {
    let clock = FakeClock::new();
    let mut timer = SleepTimer::new();
    timer.arm(SleepMode::After(Duration::from_secs(30)), clock.at(0));
    // A single tick, well past the deadline: the fade window was never entered, so the
    // timer never touched the volume and must not claim to.
    assert_eq!(
        timer.poll(tick_at(&clock, 300, Some(300))),
        SleepAction::Expired { restore: None }
    );
}

#[test]
fn end_of_track_follows_the_track_rather_than_a_deadline() {
    let clock = FakeClock::new();
    let mut timer = SleepTimer::new();
    timer.arm(SleepMode::EndOfTrack, clock.at(0));

    // The clock moving does nothing by itself: the track's own remaining time decides.
    assert_eq!(
        timer.poll(tick_at(&clock, 3_600, Some(90))),
        SleepAction::Counting {
            remaining: Duration::from_secs(90),
            restore: None,
        }
    );
    assert!(matches!(
        timer.poll(tick_at(&clock, 3_600, Some(4))),
        SleepAction::Fade { .. }
    ));
    assert!(matches!(
        timer.poll(tick_at(&clock, 3_600, Some(0))),
        SleepAction::Expired { .. }
    ));
}

#[test]
fn end_of_track_with_nothing_playing_has_already_got_what_it_waited_for() {
    let clock = FakeClock::new();
    let mut timer = SleepTimer::new();
    timer.arm(SleepMode::EndOfTrack, clock.at(0));
    assert_eq!(
        timer.poll(tick_at(&clock, 0, None)),
        SleepAction::Expired { restore: None }
    );
    assert!(!timer.is_armed());
}

#[test]
fn seeking_back_out_of_the_fade_puts_the_volume_back_and_keeps_counting() {
    let clock = FakeClock::new();
    let mut timer = SleepTimer::new();
    timer.arm(SleepMode::EndOfTrack, clock.at(0));
    assert!(matches!(
        timer.poll(tick_at(&clock, 0, Some(3))),
        SleepAction::Fade { .. }
    ));
    assert_eq!(
        timer.poll(tick_at(&clock, 1, Some(120))),
        SleepAction::Counting {
            remaining: Duration::from_secs(120),
            restore: Some(DEFAULT_POSITION),
        },
        "the fade is undone when the end of the track moves away again"
    );
    // And it is handed back once, not on every later tick.
    assert_eq!(
        timer.poll(tick_at(&clock, 2, Some(119))),
        SleepAction::Counting {
            remaining: Duration::from_secs(119),
            restore: None,
        }
    );
}

#[test]
fn cancelling_restores_the_volume_only_if_the_fade_had_started() {
    let clock = FakeClock::new();
    let mut timer = SleepTimer::new();

    timer.arm(HALF_HOUR, clock.at(0));
    timer.poll(tick_at(&clock, 0, Some(300)));
    assert_eq!(
        timer.cancel(),
        None,
        "nothing was faded, nothing to put back"
    );
    assert!(!timer.is_armed());

    timer.arm(SleepMode::After(Duration::from_secs(30)), clock.at(0));
    timer.poll(tick_at(&clock, 25, Some(300)));
    assert_eq!(timer.cancel(), Some(DEFAULT_POSITION));
    assert!(!timer.is_armed());
}

#[test]
fn a_manual_play_rescues_a_fade_and_leaves_a_countdown_running() {
    let clock = FakeClock::new();
    let mut timer = SleepTimer::new();

    timer.arm(HALF_HOUR, clock.at(0));
    timer.poll(tick_at(&clock, 0, Some(300)));
    assert_eq!(timer.on_manual_play(), None);
    assert!(
        timer.is_armed(),
        "pressing play during a long countdown must not throw the timer away"
    );

    timer.arm(SleepMode::After(Duration::from_secs(30)), clock.at(0));
    timer.poll(tick_at(&clock, 25, Some(300)));
    assert_eq!(timer.on_manual_play(), Some(DEFAULT_POSITION));
    assert!(!timer.is_armed(), "a play press during the fade cancels");

    assert_eq!(SleepTimer::new().on_manual_play(), None);
}

#[test]
fn re_arming_mid_fade_starts_over_and_gives_the_volume_back() {
    let clock = FakeClock::new();
    let mut timer = SleepTimer::new();
    timer.arm(SleepMode::After(Duration::from_secs(30)), clock.at(0));
    timer.poll(tick_at(&clock, 25, Some(300)));

    assert_eq!(
        timer.arm(HALF_HOUR, clock.at(25)),
        Some(DEFAULT_POSITION),
        "the half-finished fade is undone when a new preset is picked"
    );
    assert_eq!(timer.mode(), Some(HALF_HOUR));
    assert_eq!(
        timer.poll(tick_at(&clock, 25, Some(300))),
        SleepAction::Counting {
            remaining: Duration::from_secs(30 * 60),
            restore: None,
        }
    );
}

#[test]
fn a_fade_from_a_muted_slider_stays_silent_rather_than_fading_up() {
    let clock = FakeClock::new();
    let mut timer = SleepTimer::new();
    timer.arm(SleepMode::After(Duration::from_secs(30)), clock.at(0));
    let muted = SleepTick {
        volume_position: 0.0,
        ..tick_at(&clock, 25, Some(300))
    };
    assert_eq!(
        timer.poll(muted),
        SleepAction::Fade {
            remaining: Duration::from_secs(5),
            position: 0.0,
        }
    );
    // A broken slider position cannot turn into a volume jump either.
    assert_eq!(fade_position(f32::NAN, FADE), 0.0);
    assert_eq!(fade_position(4.0, FADE), 1.0);
}

#[test]
fn the_presets_are_the_five_durations_plus_the_end_of_the_track() {
    let labels: Vec<String> = SleepMode::PRESETS.iter().map(|mode| mode.label()).collect();
    assert_eq!(
        labels,
        vec![
            "5 minutes",
            "15 minutes",
            "30 minutes",
            "45 minutes",
            "60 minutes",
            "End of track",
        ]
    );
    assert_eq!(
        SleepMode::After(Duration::from_secs(60)).label(),
        "1 minute"
    );
    assert_eq!(
        SleepMode::After(Duration::from_secs(90)).label(),
        "2 minutes"
    );
    assert_eq!(SleepMode::After(Duration::ZERO).label(), "1 minute");
}
