use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use app_core::PlaybackStatus;

use crate::awake::inhibitor::{InhibitLease, Inhibitor};

/// Holds exactly one inhibitor while the player is playing and the setting allows it,
/// and none otherwise.
///
/// All the policy, none of the D-Bus: the whole "when is the system kept awake" rule is
/// these thirty lines, tested against a counting fake inhibitor. The thread in
/// `runner.rs` only feeds it player states.
pub struct AwakeKeeper {
    inhibitor: Arc<dyn Inhibitor>,
    /// The user's `keep_awake` setting, shared with whoever pumps the settings hub.
    enabled: Arc<AtomicBool>,
    lease: Option<Box<dyn InhibitLease>>,
    /// The last status seen, so `reapply` can act on a setting change without waiting
    /// for the player to say anything.
    status: PlaybackStatus,
}

impl AwakeKeeper {
    pub fn new(inhibitor: Arc<dyn Inhibitor>, enabled: Arc<AtomicBool>) -> Self {
        Self {
            inhibitor,
            enabled,
            lease: None,
            status: PlaybackStatus::Stopped,
        }
    }

    pub fn is_holding(&self) -> bool {
        self.lease.is_some()
    }

    /// Takes the inhibitor on the first `Playing` and drops it on anything else.
    /// Idempotent in both directions: a burst of `Playing` snapshots (a seek, a volume
    /// change, a track change) keeps the one lease it already has rather than taking a
    /// second.
    pub fn apply(&mut self, status: PlaybackStatus) {
        self.status = status;
        self.reapply();
    }

    /// Re-decides from the last status and the current setting. Called on every poll, so
    /// turning the setting off releases what is held without a player event.
    pub fn reapply(&mut self) {
        match self.status {
            PlaybackStatus::Playing if self.enabled.load(Ordering::Relaxed) => self.hold(),
            _ => self.release(),
        }
    }

    /// Releases whatever is held. Called when the setting is turned off and when the
    /// runner stops.
    pub fn release(&mut self) {
        self.lease = None;
    }

    fn hold(&mut self) {
        if self.lease.is_some() {
            return;
        }
        match self.inhibitor.take() {
            Ok(lease) => self.lease = Some(lease),
            // Not fatal and not shown: playback is fine, the screen may blank. Logged
            // once per attempt at debug, like every other optional integration.
            Err(err) => tracing::debug!(
                inhibitor = self.inhibitor.name(),
                %err,
                "no idle inhibitor was taken"
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;
    use crate::awake::error::AwakeError;

    /// Counts how many leases were taken and how many are still alive.
    #[derive(Default)]
    struct Counting {
        taken: AtomicUsize,
        alive: Arc<AtomicUsize>,
        refuse: bool,
    }

    struct CountedLease(Arc<AtomicUsize>);

    impl InhibitLease for CountedLease {}

    impl Drop for CountedLease {
        fn drop(&mut self) {
            self.0.fetch_sub(1, Ordering::SeqCst);
        }
    }

    impl Inhibitor for Counting {
        fn take(&self) -> Result<Box<dyn InhibitLease>, AwakeError> {
            if self.refuse {
                return Err(AwakeError::NoSystemBus);
            }
            self.taken.fetch_add(1, Ordering::SeqCst);
            self.alive.fetch_add(1, Ordering::SeqCst);
            Ok(Box::new(CountedLease(Arc::clone(&self.alive))))
        }

        fn name(&self) -> &'static str {
            "counting"
        }
    }

    fn keeper(inhibitor: Arc<dyn Inhibitor>) -> AwakeKeeper {
        AwakeKeeper::new(inhibitor, Arc::new(AtomicBool::new(true)))
    }

    fn counting() -> (Arc<Counting>, Arc<AtomicUsize>) {
        let inhibitor = Arc::new(Counting::default());
        let alive = Arc::clone(&inhibitor.alive);
        (inhibitor, alive)
    }

    #[test]
    fn playing_takes_an_inhibitor_and_pausing_releases_it() {
        let (inhibitor, alive) = counting();
        let mut keeper = keeper(inhibitor.clone());
        assert!(!keeper.is_holding());

        keeper.apply(PlaybackStatus::Playing);
        assert!(keeper.is_holding());
        assert_eq!(alive.load(Ordering::SeqCst), 1);

        keeper.apply(PlaybackStatus::Paused);
        assert!(!keeper.is_holding());
        assert_eq!(alive.load(Ordering::SeqCst), 0, "the lease is dropped");

        keeper.apply(PlaybackStatus::Playing);
        keeper.apply(PlaybackStatus::Stopped);
        assert!(!keeper.is_holding());
        assert_eq!(alive.load(Ordering::SeqCst), 0);
        assert_eq!(inhibitor.taken.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn a_run_of_playing_states_holds_one_inhibitor_not_many() {
        let (inhibitor, alive) = counting();
        let mut keeper = keeper(inhibitor.clone());
        for _ in 0..10 {
            keeper.apply(PlaybackStatus::Playing);
        }
        assert_eq!(inhibitor.taken.load(Ordering::SeqCst), 1);
        assert_eq!(alive.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn dropping_the_keeper_releases_what_it_held() {
        let (inhibitor, alive) = counting();
        let mut keeper = keeper(inhibitor);
        keeper.apply(PlaybackStatus::Playing);
        drop(keeper);
        assert_eq!(alive.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn turning_the_setting_off_releases_a_held_inhibitor() {
        let (inhibitor, alive) = counting();
        let enabled = Arc::new(AtomicBool::new(true));
        let mut keeper = AwakeKeeper::new(inhibitor, Arc::clone(&enabled));
        keeper.apply(PlaybackStatus::Playing);
        assert!(keeper.is_holding());

        enabled.store(false, Ordering::Relaxed);
        keeper.reapply();
        assert!(!keeper.is_holding(), "the setting wins over the status");
        assert_eq!(alive.load(Ordering::SeqCst), 0);

        enabled.store(true, Ordering::Relaxed);
        keeper.reapply();
        assert!(
            keeper.is_holding(),
            "turning it back on while still playing takes it again"
        );
    }

    #[test]
    fn the_setting_off_from_the_start_never_takes_anything() {
        let (inhibitor, _) = counting();
        let mut keeper = AwakeKeeper::new(inhibitor.clone(), Arc::new(AtomicBool::new(false)));
        keeper.apply(PlaybackStatus::Playing);
        assert!(!keeper.is_holding());
        assert_eq!(inhibitor.taken.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn a_refusing_system_is_not_an_error_the_user_sees() {
        let inhibitor = Arc::new(Counting {
            refuse: true,
            ..Counting::default()
        });
        let mut keeper = keeper(inhibitor);
        keeper.apply(PlaybackStatus::Playing);
        assert!(
            !keeper.is_holding(),
            "nothing is held, and playback carried on regardless"
        );
    }
}
