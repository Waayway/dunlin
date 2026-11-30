use std::time::Duration;

use app_core::CoreError;

/// Simulated network behavior for `FakeCatalog`/`FakeLibrary`, used by `dunlin
/// --fake --fake-delay-ms <ms>` / `--fake-fail` to screenshot the `Loadable`
/// `Loading`/`Failed` states without a real account or network.
#[derive(Debug, Clone, Copy, Default)]
pub struct Sim {
    pub delay: Option<Duration>,
    pub fail: bool,
}

impl Sim {
    /// Waits `delay` (if any), then fails with a fixed message if `fail` is set.
    /// Called first thing in every fake `Catalog`/`Library` method.
    pub(crate) async fn check(&self) -> Result<(), CoreError> {
        if let Some(delay) = self.delay {
            sleep(delay).await;
        }
        if self.fail {
            return Err(CoreError::Other(
                "simulated failure (--fake-fail)".to_string(),
            ));
        }
        Ok(())
    }
}

/// An executor-agnostic async sleep: a real OS thread does the blocking wait and
/// wakes the future through a channel, so this never blocks whatever polls it
/// (gpui's own executor, in practice) the way `std::thread::sleep` directly would.
pub(crate) async fn sleep(duration: Duration) {
    let (tx, rx) = futures_channel::oneshot::channel();
    std::thread::spawn(move || {
        std::thread::sleep(duration);
        let _ = tx.send(());
    });
    let _ = rx.await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_delay_or_failure_succeeds_immediately() {
        assert!(pollster::block_on(Sim::default().check()).is_ok());
    }

    #[test]
    fn fail_without_delay_fails_immediately() {
        let sim = Sim {
            delay: None,
            fail: true,
        };
        assert!(pollster::block_on(sim.check()).is_err());
    }

    #[test]
    fn delay_then_success() {
        let sim = Sim {
            delay: Some(Duration::from_millis(5)),
            fail: false,
        };
        assert!(pollster::block_on(sim.check()).is_ok());
    }

    #[test]
    fn delay_then_failure() {
        let sim = Sim {
            delay: Some(Duration::from_millis(5)),
            fail: true,
        };
        assert!(pollster::block_on(sim.check()).is_err());
    }
}
