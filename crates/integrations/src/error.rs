use thiserror::Error;

use crate::mpris::MprisError;
use crate::presence::PresenceError;
use crate::scrobble::ScrobbleError;

/// What can go wrong while starting an integration. Every variant is recoverable from the
/// app's point of view: that integration stays off and the player keeps playing.
#[derive(Debug, Error)]
pub enum IntegrationError {
    #[error("mpris: {0}")]
    Mpris(#[from] MprisError),
    #[error("scrobbling: {0}")]
    Scrobble(#[from] ScrobbleError),
    #[error("presence: {0}")]
    Presence(#[from] PresenceError),
    #[error("could not start a worker thread: {0}")]
    Thread(String),
    #[error("could not open the offline queue: {0}")]
    Queue(String),
}

impl IntegrationError {
    /// Whether this is "the user has not set it up", which the app should report calmly
    /// rather than as a failure.
    pub fn is_not_configured(&self) -> bool {
        match self {
            IntegrationError::Scrobble(err) => {
                matches!(err, ScrobbleError::NotConfigured(_))
            }
            IntegrationError::Presence(err) => matches!(err, PresenceError::NotConfigured),
            IntegrationError::Mpris(err) => {
                matches!(err, MprisError::NoSessionBus | MprisError::Unsupported)
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_credentials_and_a_missing_bus_read_as_not_configured() {
        assert!(
            IntegrationError::from(ScrobbleError::NotConfigured("Last.fm")).is_not_configured()
        );
        assert!(IntegrationError::from(PresenceError::NotConfigured).is_not_configured());
        assert!(IntegrationError::from(MprisError::NoSessionBus).is_not_configured());
        // "this OS has no MPRIS" is the same kind of calm: nothing is broken, the feature
        // is simply not there — and the message is what tells the user which it is.
        assert!(IntegrationError::from(MprisError::Unsupported).is_not_configured());
    }

    #[test]
    fn a_real_failure_does_not() {
        assert!(!IntegrationError::from(MprisError::Bus("taken".to_string())).is_not_configured());
        assert!(
            !IntegrationError::from(ScrobbleError::Transient("offline".to_string()))
                .is_not_configured()
        );
    }

    #[test]
    fn the_message_names_the_integration() {
        let err = IntegrationError::from(MprisError::NoSessionBus);
        assert!(err.to_string().starts_with("mpris:"), "{err}");
    }
}
