//! The sleep timer, driven by a fake clock. Nothing in this file waits for anything: a
//! one-minute countdown is two `pump` calls apart.

mod support;

use std::time::{Duration, Instant};

use dunlin_core::Core;
use dunlin_core::dto::{PlaySource, PlaybackStatus, SleepTimer};
use support::{ALBUM, SEED, run};

/// The fake clock: one base instant plus an offset per tick, exactly as
/// `app_queue`'s own sleep tests do it.
struct Clock {
    base: Instant,
}

impl Clock {
    fn at(&self, secs: u64) -> Instant {
        self.base + Duration::from_secs(secs)
    }
}

fn playing(core: &Core) {
    run(core.play(PlaySource::Album {
        id: ALBUM.to_string(),
        start_at: None,
    }))
    .expect("the fixture album plays");
}

#[test]
fn an_unarmed_timer_is_off_and_has_no_countdown() {
    let core = Core::fake(SEED);
    playing(&core);
    let snapshot = core.player_state();
    assert_eq!(snapshot.sleep_timer, SleepTimer::Off);
    assert_eq!(snapshot.sleep_remaining_secs, None);
}

#[test]
fn a_countdown_fades_out_and_then_pauses() {
    let core = Core::fake(SEED);
    playing(&core);
    run(core.set_volume_position(0.7)).expect("sets the volume");

    let clock = Clock {
        base: Instant::now(),
    };
    run(core.set_sleep_timer(SleepTimer::After { minutes: 1 })).expect("arms");
    assert_eq!(
        core.player_state().sleep_timer,
        SleepTimer::After { minutes: 1 }
    );

    // Well outside the ten-second fade: still playing, volume untouched.
    let counting = core.pump(clock.at(30));
    assert!(!counting.sleep_expired);
    assert_eq!(counting.snapshot.status, PlaybackStatus::Playing);
    assert!((counting.snapshot.volume_position - 0.7).abs() < 1e-3);

    // Inside the fade: the volume has been pulled down, and playback has not stopped.
    let fading = core.pump(clock.at(55));
    assert!(!fading.sleep_expired);
    assert_eq!(fading.snapshot.status, PlaybackStatus::Playing);
    assert!(
        fading.snapshot.volume_position < 0.7,
        "the fade rides the volume down, got {}",
        fading.snapshot.volume_position
    );

    // Time up: paused, the volume put back where the fade started, timer disarmed.
    let expired = core.pump(clock.at(61));
    assert!(expired.sleep_expired);
    assert_eq!(expired.snapshot.status, PlaybackStatus::Paused);
    assert_eq!(expired.snapshot.sleep_timer, SleepTimer::Off);
    assert!(
        (expired.snapshot.volume_position - 0.7).abs() < 1e-3,
        "the volume the timer borrowed is handed back"
    );

    // And expiry is reported once.
    assert!(!core.pump(clock.at(62)).sleep_expired);
}

#[test]
fn cancelling_a_fade_puts_the_volume_back_and_keeps_playing() {
    let core = Core::fake(SEED);
    playing(&core);
    run(core.set_volume_position(0.7)).expect("sets the volume");
    let clock = Clock {
        base: Instant::now(),
    };

    run(core.set_sleep_timer(SleepTimer::After { minutes: 1 })).expect("arms");
    let faded = core.pump(clock.at(55)).snapshot.volume_position;
    assert!(faded < 0.7);

    run(core.set_sleep_timer(SleepTimer::Off)).expect("cancels");
    let snapshot = core.player_state();
    assert_eq!(snapshot.sleep_timer, SleepTimer::Off);
    assert!((snapshot.volume_position - 0.7).abs() < 1e-3);
    assert_eq!(snapshot.status, PlaybackStatus::Playing);
}

#[test]
fn end_of_track_follows_the_track_rather_than_the_clock() {
    let core = Core::fake(SEED);
    playing(&core);
    let clock = Clock {
        base: Instant::now(),
    };
    run(core.set_sleep_timer(SleepTimer::EndOfTrack)).expect("arms");

    // An hour of clock does nothing by itself: the track has 198 s to run.
    let counting = core.pump(clock.at(3_600));
    assert!(!counting.sleep_expired);
    assert_eq!(counting.snapshot.status, PlaybackStatus::Playing);

    // Seek to four seconds from the end: that is inside the fade.
    run(core.seek(194_000)).expect("seeks");
    assert!(!core.pump(clock.at(3_601)).sleep_expired);

    // And to the very end: the timer has what it was waiting for.
    run(core.seek(198_000)).expect("seeks");
    let expired = core.pump(clock.at(3_602));
    assert!(expired.sleep_expired);
    assert_eq!(expired.snapshot.status, PlaybackStatus::Paused);
}

#[test]
fn every_preset_the_menu_offers_can_be_armed_and_read_back() {
    let core = Core::fake(SEED);
    playing(&core);
    for preset in SleepTimer::PRESETS {
        run(core.set_sleep_timer(preset)).expect("arms");
        assert_eq!(core.player_state().sleep_timer, preset, "{preset:?}");
    }
}
