//! Keep-awake: while something is playing, ask the desktop not to blank the screen or
//! idle-suspend, and let go the moment it pauses.
//!
//! Split the same way the other integrations are: a per-OS seam (`Inhibitor`), three real
//! implementations (logind on Linux, `IOPMAssertion` on macOS, `SetThreadExecutionState`
//! on Windows), a stub for anything else, the policy on its own (`AwakeKeeper`, which is
//! what the tests exercise) and a thread that feeds the policy from
//! `app_core::Player::subscribe`.

mod error;
mod inhibitor;
mod keeper;
#[cfg(target_os = "linux")]
mod logind;
mod noop;
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod power;
mod runner;

use std::sync::Arc;

pub use error::AwakeError;
pub use inhibitor::{InhibitLease, Inhibitor};
pub use keeper::AwakeKeeper;
#[cfg(target_os = "linux")]
pub use logind::LogindInhibitor;
pub use noop::NoInhibitor;
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub use power::PowerInhibitor;
pub use runner::{AwakeHandle, start};

/// The inhibitor for this machine. The one place the per-OS choice is made.
#[cfg(target_os = "linux")]
pub fn default_inhibitor() -> Arc<dyn Inhibitor> {
    Arc::new(LogindInhibitor)
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
pub fn default_inhibitor() -> Arc<dyn Inhibitor> {
    Arc::new(PowerInhibitor)
}

/// Anything else — Android, the BSDs, a target nobody has tried — gets the stub that
/// cheerfully does nothing. The honest placeholder: the setting still toggles, the screen
/// simply blanks.
#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
pub fn default_inhibitor() -> Arc<dyn Inhibitor> {
    Arc::new(NoInhibitor)
}

/// The names `default_inhibitor` can answer with, as a pure table. Here rather than
/// inline in the test so the OS-to-backend mapping is one list a reader can check against
/// the `cfg`s above, on a host that can only ever execute one of its arms.
pub fn expected_inhibitor_name(target_os: &str) -> &'static str {
    match target_os {
        "linux" => "logind",
        "macos" => "iopm",
        "windows" => "execution-state",
        _ => "none",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_os_has_a_named_backend_and_the_rest_fall_back_to_the_stub() {
        assert_eq!(expected_inhibitor_name("linux"), "logind");
        assert_eq!(expected_inhibitor_name("macos"), "iopm");
        assert_eq!(expected_inhibitor_name("windows"), "execution-state");
        assert_eq!(expected_inhibitor_name("android"), "none");
        assert_eq!(expected_inhibitor_name("freebsd"), "none");
    }

    /// Checks the arm this host actually compiled, against the same table.
    #[test]
    fn the_platform_default_matches_the_table_for_this_os() {
        assert_eq!(
            default_inhibitor().name(),
            expected_inhibitor_name(std::env::consts::OS)
        );
    }
}
