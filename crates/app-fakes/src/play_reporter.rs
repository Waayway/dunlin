use app_core::{Listen, PlayReporter};

/// Discards every listen. Used by `--fake` mode and anywhere else a `PlayReporter` is
/// required but there is no real TIDAL session to report to.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoopPlayReporter;

impl PlayReporter for NoopPlayReporter {
    fn report(&self, _listen: Listen) {}
}
