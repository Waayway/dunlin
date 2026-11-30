//! Keep-awake: while something is playing, ask the desktop not to blank the screen or
//! idle-suspend, and let go the moment it pauses.
//!
//! Split the same way the other integrations are: a per-OS seam (`Inhibitor`), one real
//! implementation (logind on Linux), a stub for the rest, the policy on its own
//! (`AwakeKeeper`, which is what the tests exercise) and a thread that feeds the policy
//! from `app_core::Player::subscribe`.

mod error;
mod inhibitor;
mod keeper;
#[cfg(target_os = "linux")]
mod logind;
mod noop;
mod runner;

use std::sync::Arc;

pub use error::AwakeError;
pub use inhibitor::{InhibitLease, Inhibitor};
pub use keeper::AwakeKeeper;
#[cfg(target_os = "linux")]
pub use logind::LogindInhibitor;
pub use noop::NoInhibitor;
pub use runner::{AwakeHandle, start};

/// The inhibitor for this machine: logind on Linux, the no-op stub everywhere else.
/// The one place the per-OS choice is made.
#[cfg(target_os = "linux")]
pub fn default_inhibitor() -> Arc<dyn Inhibitor> {
    Arc::new(LogindInhibitor)
}

/// macOS (`IOPMAssertionCreateWithName`) and Windows (`SetThreadExecutionState`) have
/// equivalents; neither is written yet, and a stub that cheerfully does nothing is the
/// honest placeholder — the setting still toggles, the screen simply blanks.
#[cfg(not(target_os = "linux"))]
pub fn default_inhibitor() -> Arc<dyn Inhibitor> {
    Arc::new(NoInhibitor)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_platform_default_is_logind_on_linux_and_a_stub_elsewhere() {
        let expected = if cfg!(target_os = "linux") {
            "logind"
        } else {
            "none"
        };
        assert_eq!(default_inhibitor().name(), expected);
    }
}
