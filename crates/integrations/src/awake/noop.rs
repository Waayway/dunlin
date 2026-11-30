use crate::awake::error::AwakeError;
use crate::awake::inhibitor::{InhibitLease, Inhibitor};

/// The stub for every platform that has no implementation yet (macOS, Windows) and the
/// fallback when the user has turned keep-awake off.
///
/// Succeeds rather than failing: "nothing to inhibit here" is not an error the UI should
/// show, and a keeper that got an error would retry it on every state change.
#[derive(Debug, Default)]
pub struct NoInhibitor;

struct NoLease;

impl InhibitLease for NoLease {}

impl Inhibitor for NoInhibitor {
    fn take(&self) -> Result<Box<dyn InhibitLease>, AwakeError> {
        Ok(Box::new(NoLease))
    }

    fn name(&self) -> &'static str {
        "none"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stub_succeeds_and_holds_nothing() {
        let inhibitor = NoInhibitor;
        assert_eq!(inhibitor.name(), "none");
        let lease = inhibitor.take().expect("the stub never fails");
        drop(lease);
        // Twice, because the keeper may take a second lease after releasing the first.
        assert!(inhibitor.take().is_ok());
    }
}
