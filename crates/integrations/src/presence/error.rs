use thiserror::Error;

/// Why presence is not showing. None of these are fatal: Discord not running is the
/// ordinary case, and the service retries with backoff.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum PresenceError {
    /// No Discord application id (`DUNLIN_DISCORD_APP_ID` or the config key), which is the
    /// normal state until the owner registers an application.
    #[error("Discord presence is not configured: set DUNLIN_DISCORD_APP_ID")]
    NotConfigured,
    /// Discord is not running, or its IPC socket refused us.
    #[error("Discord is not reachable: {0}")]
    NotConnected(String),
    /// The connection was up but this update failed.
    #[error("Discord rejected the update: {0}")]
    Update(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_variant_says_what_the_user_can_do() {
        assert!(
            PresenceError::NotConfigured
                .to_string()
                .contains("DUNLIN_DISCORD_APP_ID")
        );
        assert!(
            PresenceError::NotConnected("no socket".to_string())
                .to_string()
                .contains("no socket")
        );
        assert!(
            PresenceError::Update("bad payload".to_string())
                .to_string()
                .contains("bad payload")
        );
    }
}
