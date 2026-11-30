use std::sync::{Arc, Mutex};

use dunlin_core::Subscription;
use dunlin_core::dto::PlayerSnapshot;

/// Where player snapshots go. Kotlin turns one of these into a
/// `MutableStateFlow`/`callbackFlow`, Swift into an `AsyncStream`.
///
/// Called on the core's own pump thread, so an implementation must not block: hand the
/// snapshot to a flow and return.
#[uniffi::export(with_foreign)]
pub trait PlayerListener: Send + Sync {
    fn on_state(&self, snapshot: PlayerSnapshot);
}

/// A live subscription. Call [`SubscriptionHandle::cancel`] from the shell's
/// `onCleared`/`deinit`; dropping it does the same, so a forgotten handle does not leak
/// a thread.
#[derive(uniffi::Object)]
pub struct SubscriptionHandle {
    inner: Mutex<Option<Subscription>>,
}

#[uniffi::export]
impl SubscriptionHandle {
    /// Stops the pump thread and waits for it. Idempotent: calling it twice, or after
    /// the handle has been dropped on the foreign side, is a no-op.
    pub fn cancel(&self) {
        let taken = match self.inner.lock() {
            Ok(mut guard) => guard.take(),
            Err(poisoned) => poisoned.into_inner().take(),
        };
        drop(taken);
    }
}

impl SubscriptionHandle {
    pub(crate) fn new(subscription: Subscription) -> Arc<Self> {
        Arc::new(Self {
            inner: Mutex::new(Some(subscription)),
        })
    }
}

/// A foreign [`PlayerListener`] as the facade's own listener trait.
pub(crate) struct ForeignListener {
    listener: Arc<dyn PlayerListener>,
}

impl ForeignListener {
    /// Named `wrap` rather than `new` for the same reason as `ForeignSecretStore::wrap`:
    /// it returns the trait object the facade takes, not a `Self`.
    pub(crate) fn wrap(listener: Arc<dyn PlayerListener>) -> Arc<dyn dunlin_core::PlayerListener> {
        Arc::new(Self { listener })
    }
}

impl dunlin_core::PlayerListener for ForeignListener {
    fn on_state(&self, snapshot: PlayerSnapshot) {
        self.listener.on_state(snapshot);
    }
}
