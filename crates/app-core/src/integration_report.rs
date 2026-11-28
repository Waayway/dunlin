use std::time::SystemTime;

use crate::IntegrationKind;

/// What one integration is doing, in the words the settings page needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntegrationHealth {
    /// Running.
    Running,
    /// Turned off by the user.
    Disabled,
    /// On, but something the user has to provide is missing (a token, an API key, an
    /// application id, a session bus). Shown calmly; it is not a failure.
    NotConfigured,
    /// It should have been running and could not start.
    Failed,
}

/// One row's worth of truth about an integration.
///
/// Deliberately flat and free of any type from the `integrations` crate: the settings page
/// renders this and nothing else, so the UI crate needs neither reqwest nor mpris-server
/// nor discord-rich-presence to show that ListenBrainz has three listens waiting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntegrationReport {
    pub kind: IntegrationKind,
    pub health: IntegrationHealth,
    /// One sentence for the row: why it is not running, or what it is doing. Never a
    /// secret — implementations must not put a token or a session key in here.
    pub detail: String,
    /// The account the service knows this user as, once it has been checked.
    pub account: Option<String>,
    /// Listens waiting on disk (scrobbling services only).
    pub queued: usize,
    /// When this service last accepted a listen.
    pub last_submitted: Option<SystemTime>,
    /// Whether the part of the setup that comes from the environment is in place: the
    /// Last.fm API key and secret, the Discord application id. When this is false the row
    /// has to say so instead of offering a button that cannot work.
    pub env_ready: bool,
    /// Whether the user's own secret is stored: a ListenBrainz token, a Last.fm session.
    pub connected: bool,
}

impl IntegrationReport {
    /// A report with nothing set yet, for an implementation to fill in field by field.
    pub fn new(kind: IntegrationKind, health: IntegrationHealth) -> Self {
        Self {
            kind,
            health,
            detail: String::new(),
            account: None,
            queued: 0,
            last_submitted: None,
            env_ready: true,
            connected: false,
        }
    }

    pub fn with_detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = detail.into();
        self
    }

    pub fn with_account(mut self, account: Option<String>) -> Self {
        self.connected = self.connected || account.is_some();
        self.account = account;
        self
    }

    pub fn is_running(&self) -> bool {
        self.health == IntegrationHealth::Running
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fresh_report_is_empty_but_for_its_kind_and_health() {
        let report = IntegrationReport::new(IntegrationKind::Mpris, IntegrationHealth::Running);
        assert!(report.is_running());
        assert!(report.detail.is_empty());
        assert_eq!(report.account, None);
        assert_eq!(report.queued, 0);
        assert!(!report.connected);
        assert!(report.env_ready);
    }

    #[test]
    fn an_account_implies_the_user_is_connected() {
        let report =
            IntegrationReport::new(IntegrationKind::ListenBrainz, IntegrationHealth::Running)
                .with_account(Some("someone".to_string()))
                .with_detail("sending listens");
        assert!(report.connected);
        assert_eq!(report.account.as_deref(), Some("someone"));
        assert_eq!(report.detail, "sending listens");
    }
}
