use std::sync::Mutex;
use std::sync::mpsc::{Receiver, Sender, channel};

use crate::status::IntegrationStatus;

/// Fans every status change out to whoever is listening (the settings page, through the
/// app's own bridge).
///
/// The same shape as `app_core::Player::subscribe` and `app_settings::SettingsHub`: a
/// `Mutex<Vec<Sender>>`, a plain `std::sync::mpsc` channel per subscriber, and senders
/// whose receiver has gone are dropped on the next broadcast. Deliberately not a new
/// dependency on a watch-channel crate for four status lines.
#[derive(Debug, Default)]
pub struct StatusHub {
    subscribers: Mutex<Vec<Sender<Vec<IntegrationStatus>>>>,
}

impl StatusHub {
    pub fn new() -> Self {
        Self::default()
    }

    /// A receiver that gets the whole list of statuses on every change.
    pub fn subscribe(&self) -> Receiver<Vec<IntegrationStatus>> {
        let (sender, receiver) = channel();
        self.lock().push(sender);
        receiver
    }

    /// Sends `statuses` to every live subscriber and forgets the dead ones.
    pub fn broadcast(&self, statuses: &[IntegrationStatus]) {
        self.lock()
            .retain(|sender| sender.send(statuses.to_vec()).is_ok());
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Vec<Sender<Vec<IntegrationStatus>>>> {
        match self.subscribers.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_core::IntegrationKind;

    fn statuses() -> Vec<IntegrationStatus> {
        vec![IntegrationStatus::running(IntegrationKind::Mpris)]
    }

    #[test]
    fn every_subscriber_gets_every_broadcast() {
        let hub = StatusHub::new();
        let first = hub.subscribe();
        let second = hub.subscribe();

        hub.broadcast(&statuses());

        assert_eq!(first.try_recv().unwrap(), statuses());
        assert_eq!(second.try_recv().unwrap(), statuses());
    }

    #[test]
    fn a_dropped_subscriber_is_forgotten_rather_than_an_error() {
        let hub = StatusHub::new();
        let gone = hub.subscribe();
        let kept = hub.subscribe();
        drop(gone);

        hub.broadcast(&statuses());
        hub.broadcast(&statuses());

        assert_eq!(hub.lock().len(), 1);
        assert_eq!(kept.try_recv().unwrap(), statuses());
    }

    #[test]
    fn a_hub_with_no_subscribers_is_happy() {
        StatusHub::new().broadcast(&statuses());
    }
}
