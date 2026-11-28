use crate::error::IntegrationError;

/// What one integration is doing, for the app to show in settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IntegrationState {
    /// Running.
    Running,
    /// Turned off in the config.
    Disabled,
    /// The user (or the environment) has not set it up: no token, no API key, no session
    /// bus. Not an error.
    NotConfigured(String),
    /// It was meant to run and could not start.
    Failed(String),
}

/// One line per integration: what it is and what it is doing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntegrationStatus {
    pub name: &'static str,
    pub state: IntegrationState,
}

impl IntegrationStatus {
    pub fn running(name: &'static str) -> Self {
        Self {
            name,
            state: IntegrationState::Running,
        }
    }

    pub fn disabled(name: &'static str) -> Self {
        Self {
            name,
            state: IntegrationState::Disabled,
        }
    }

    /// Classifies a start-up error: "not set up yet" reads differently from "broken".
    pub fn from_error(name: &'static str, error: &IntegrationError) -> Self {
        let message = error.to_string();
        let state = if error.is_not_configured() {
            IntegrationState::NotConfigured(message)
        } else {
            IntegrationState::Failed(message)
        };
        Self { name, state }
    }

    pub fn is_running(&self) -> bool {
        self.state == IntegrationState::Running
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mpris::MprisError;
    use crate::scrobble::ScrobbleError;

    #[test]
    fn a_missing_token_is_not_configured_rather_than_failed() {
        let error = IntegrationError::from(ScrobbleError::NotConfigured("ListenBrainz"));
        let status = IntegrationStatus::from_error("ListenBrainz", &error);
        assert!(matches!(status.state, IntegrationState::NotConfigured(_)));
        assert!(!status.is_running());
    }

    #[test]
    fn a_taken_bus_name_is_a_failure() {
        let error = IntegrationError::from(MprisError::Bus("name taken".to_string()));
        let status = IntegrationStatus::from_error("MPRIS", &error);
        match status.state {
            IntegrationState::Failed(message) => assert!(message.contains("name taken")),
            other => panic!("expected a failure, got {other:?}"),
        }
    }

    #[test]
    fn running_and_disabled_are_distinguishable() {
        assert!(IntegrationStatus::running("MPRIS").is_running());
        assert!(!IntegrationStatus::disabled("MPRIS").is_running());
    }
}
