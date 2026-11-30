use crate::awake::error::AwakeError;
use crate::awake::inhibitor::{InhibitLease, Inhibitor};

/// The macOS and Windows idle inhibitor, over `keepawake`.
///
/// Two very different system calls behind one `take()`:
///
/// * macOS — `IOPMAssertionCreateWithName` with `PreventUserIdleSystemSleep` *and*
///   `PreventUserIdleDisplaySleep`. Visible to the owner with `pmset -g assertions`.
/// * Windows — `SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED |
///   ES_DISPLAY_REQUIRED)`, restored to its previous value on drop. Visible with
///   `powercfg /requests`.
///
/// `sleep` is deliberately off: `ES_AWAYMODE_REQUIRED` and `PreventSystemSleep` keep the
/// machine awake through a *deliberate* lid close or Sleep menu item, which is not what
/// "don't blank the screen while music plays" means. We only ask the system not to go idle
/// on its own.
///
/// Thread note that matters on Windows: `SetThreadExecutionState` is scoped to the calling
/// thread, so taking and releasing the lease must happen on the same thread. `AwakeKeeper`
/// is owned by the `dunlin-keep-awake` thread for its whole life (`awake::runner`), which
/// is what makes that true here.
#[derive(Debug, Default)]
pub struct PowerInhibitor;

/// Held only for its `Drop`, which is what releases the assertion / restores the previous
/// execution state.
struct PowerLease {
    _awake: keepawake::KeepAwake,
}

impl InhibitLease for PowerLease {}

impl Inhibitor for PowerInhibitor {
    fn take(&self) -> Result<Box<dyn InhibitLease>, AwakeError> {
        let awake = keepawake::Builder::default()
            .display(true)
            .idle(true)
            .reason("Dunlin is playing audio")
            .app_name("Dunlin")
            .app_reverse_domain("com.vanwaaij.dunlin")
            .create()
            .map_err(|err| AwakeError::Refused(err.to_string()))?;
        Ok(Box::new(PowerLease { _awake: awake }))
    }

    fn name(&self) -> &'static str {
        if cfg!(target_os = "macos") {
            "iopm"
        } else {
            "execution-state"
        }
    }
}
