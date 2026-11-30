use crate::awake::error::AwakeError;

/// A held system inhibitor. Releasing is `Drop`, not a method: whatever stops holding it
/// — a pause, a quit, a panic unwinding the player thread — releases it, and there is no
/// "I forgot to call release" path.
pub trait InhibitLease: Send {}

/// The per-OS seam: ask the system not to idle while audio plays.
///
/// Linux has `LogindInhibitor` (a real logind `Inhibit` call), macOS and Windows share
/// `PowerInhibitor` (`IOPMAssertion` and `SetThreadExecutionState`); anything else gets
/// `NoInhibitor` until someone with that OS writes one — `default_inhibitor()` is the
/// single place that choice is made.
pub trait Inhibitor: Send + Sync {
    /// Takes an inhibitor. The caller holds the lease for as long as it wants the system
    /// kept awake.
    fn take(&self) -> Result<Box<dyn InhibitLease>, AwakeError>;

    /// A name for logs ("logind", "none"), so a report can say which one is in use.
    fn name(&self) -> &'static str;
}
