use std::sync::Mutex;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, SystemTime};

use app_core::{
    BoxFuture, IntegrationHealth, IntegrationKind, IntegrationReport, IntegrationsControl,
};

/// Which of the interesting states the fake integrations should report.
///
/// This is what makes the settings page's integration states screenshottable and testable
/// without a session bus, a Discord client or an account anywhere: each variant is one of
/// the situations the rows have to render differently.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FakeIntegrationsState {
    /// Every integration off, nothing set up — a fresh install.
    #[default]
    AllOff,
    /// MPRIS running, ListenBrainz connected and sending, Last.fm without an API key in
    /// the environment, Discord configured but not running.
    Connected,
    /// Everything on and everything broken: no session bus, no token, no app id.
    Unconfigured,
}

/// An `IntegrationsControl` that talks to nothing.
///
/// The auth actions behave as they would against a real service — a non-empty token is
/// accepted and the row then shows an account, an empty one is refused — so the UI's own
/// branches (busy, accepted, rejected) can be driven in a test and in `--fake`.
pub struct FakeIntegrations {
    state: FakeIntegrationsState,
    /// Mutable so the fake behaves like the real thing across a "check token" click.
    connected: Mutex<Connected>,
    subscribers: Mutex<Vec<Sender<Vec<IntegrationReport>>>>,
}

#[derive(Debug, Default)]
struct Connected {
    listenbrainz: Option<String>,
    lastfm: Option<String>,
    /// Set by `begin_lastfm_auth`, consumed by `complete_lastfm_auth`, exactly as the
    /// real flow's request token is.
    lastfm_pending: bool,
}

impl Default for FakeIntegrations {
    fn default() -> Self {
        Self::new(FakeIntegrationsState::default())
    }
}

impl FakeIntegrations {
    pub fn new(state: FakeIntegrationsState) -> Self {
        let connected = match state {
            FakeIntegrationsState::Connected => Connected {
                listenbrainz: Some("fake-listener".to_string()),
                lastfm: None,
                lastfm_pending: false,
            },
            _ => Connected::default(),
        };
        Self {
            state,
            connected: Mutex::new(connected),
            subscribers: Mutex::new(Vec::new()),
        }
    }

    fn connected(&self) -> std::sync::MutexGuard<'_, Connected> {
        match self.connected.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    fn announce(&self) {
        let reports = self.reports();
        let mut subscribers = match self.subscribers.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        subscribers.retain(|sender| sender.send(reports.clone()).is_ok());
    }

    fn report(&self, kind: IntegrationKind) -> IntegrationReport {
        let connected = self.connected();
        match (self.state, kind) {
            (FakeIntegrationsState::AllOff, _) => {
                IntegrationReport::new(kind, IntegrationHealth::Disabled).with_detail("Off")
            }
            (FakeIntegrationsState::Unconfigured, IntegrationKind::Mpris) => {
                IntegrationReport::new(kind, IntegrationHealth::NotConfigured)
                    .with_detail("No session bus: the desktop's media controls are unavailable")
            }
            (FakeIntegrationsState::Unconfigured, IntegrationKind::ListenBrainz) => {
                IntegrationReport::new(kind, IntegrationHealth::NotConfigured)
                    .with_detail("No user token yet")
            }
            (FakeIntegrationsState::Unconfigured, IntegrationKind::Lastfm) => {
                let mut report = IntegrationReport::new(kind, IntegrationHealth::NotConfigured)
                    .with_detail("Not configured: set the API key (see docs/integrations.md)");
                report.env_ready = false;
                report
            }
            (FakeIntegrationsState::Unconfigured, IntegrationKind::Discord) => {
                let mut report = IntegrationReport::new(kind, IntegrationHealth::NotConfigured)
                    .with_detail("Not configured: set DUNLIN_DISCORD_APP_ID");
                report.env_ready = false;
                report
            }
            (FakeIntegrationsState::Connected, IntegrationKind::Mpris) => {
                IntegrationReport::new(kind, IntegrationHealth::Running)
                    .with_detail("Running on the session bus as org.mpris.MediaPlayer2.dunlin")
            }
            (FakeIntegrationsState::Connected, IntegrationKind::ListenBrainz) => {
                let mut report = IntegrationReport::new(kind, IntegrationHealth::Running)
                    .with_account(connected.listenbrainz.clone())
                    .with_detail("Sending listens");
                report.queued = 2;
                // Relative to now, so the row reads the same ("5 minutes ago") whenever a
                // screenshot is taken rather than ageing into "400 days ago".
                report.last_submitted = SystemTime::now().checked_sub(Duration::from_secs(300));
                report
            }
            (FakeIntegrationsState::Connected, IntegrationKind::Lastfm) => {
                let mut report = IntegrationReport::new(kind, IntegrationHealth::NotConfigured)
                    .with_account(connected.lastfm.clone())
                    .with_detail("Not configured: set the API key (see docs/integrations.md)");
                report.env_ready = false;
                report
            }
            (FakeIntegrationsState::Connected, IntegrationKind::Discord) => {
                IntegrationReport::new(kind, IntegrationHealth::Running)
                    .with_detail("Discord is not running; reconnecting in the background")
            }
        }
    }
}

impl IntegrationsControl for FakeIntegrations {
    fn reports(&self) -> Vec<IntegrationReport> {
        IntegrationKind::ALL
            .iter()
            .map(|kind| self.report(*kind))
            .collect()
    }

    fn subscribe(&self) -> Receiver<Vec<IntegrationReport>> {
        let (sender, receiver) = channel();
        match self.subscribers.lock() {
            Ok(mut guard) => guard.push(sender),
            Err(poisoned) => poisoned.into_inner().push(sender),
        }
        receiver
    }

    fn save_listenbrainz_token(&self, token: String) -> BoxFuture<'static, Result<String, String>> {
        if token.trim().is_empty() {
            return Box::pin(async { Err("That is not a valid token".to_string()) });
        }
        self.connected().listenbrainz = Some("fake-listener".to_string());
        self.announce();
        Box::pin(async { Ok("fake-listener".to_string()) })
    }

    fn forget_listenbrainz_token(&self) -> BoxFuture<'static, Result<(), String>> {
        self.connected().listenbrainz = None;
        self.announce();
        Box::pin(async { Ok(()) })
    }

    fn begin_lastfm_auth(&self) -> BoxFuture<'static, Result<String, String>> {
        self.connected().lastfm_pending = true;
        Box::pin(async {
            Ok("https://www.last.fm/api/auth/?api_key=fake&token=fake-token".to_string())
        })
    }

    fn complete_lastfm_auth(&self) -> BoxFuture<'static, Result<String, String>> {
        let mut connected = self.connected();
        if !connected.lastfm_pending {
            return Box::pin(async { Err("Start the authorisation first".to_string()) });
        }
        connected.lastfm_pending = false;
        connected.lastfm = Some("fake-scrobbler".to_string());
        drop(connected);
        self.announce();
        Box::pin(async { Ok("fake-scrobbler".to_string()) })
    }

    fn forget_lastfm_session(&self) -> BoxFuture<'static, Result<(), String>> {
        self.connected().lastfm = None;
        self.announce();
        Box::pin(async { Ok(()) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_state_reports_one_row_per_integration() {
        for state in [
            FakeIntegrationsState::AllOff,
            FakeIntegrationsState::Connected,
            FakeIntegrationsState::Unconfigured,
        ] {
            let reports = FakeIntegrations::new(state).reports();
            assert_eq!(reports.len(), IntegrationKind::ALL.len(), "{state:?}");
            for (report, kind) in reports.iter().zip(IntegrationKind::ALL) {
                assert_eq!(report.kind, kind);
                assert!(!report.detail.is_empty(), "{state:?} {kind:?}");
            }
        }
    }

    #[test]
    fn the_connected_state_has_a_listenbrainz_account_a_queue_and_no_lastfm_api_key() {
        let reports = FakeIntegrations::new(FakeIntegrationsState::Connected).reports();
        let listenbrainz = &reports[IntegrationKind::ListenBrainz.index()];
        assert_eq!(listenbrainz.account.as_deref(), Some("fake-listener"));
        assert_eq!(listenbrainz.queued, 2);
        assert!(listenbrainz.last_submitted.is_some());
        assert!(!reports[IntegrationKind::Lastfm.index()].env_ready);
    }

    #[test]
    fn a_token_is_accepted_and_shows_up_as_an_account() {
        let fake = FakeIntegrations::new(FakeIntegrationsState::Connected);
        pollster::block_on(fake.forget_listenbrainz_token()).unwrap();
        assert_eq!(
            fake.reports()[IntegrationKind::ListenBrainz.index()].account,
            None
        );

        let name = pollster::block_on(fake.save_listenbrainz_token("a-token".to_string())).unwrap();
        assert_eq!(name, "fake-listener");
        assert_eq!(
            fake.reports()[IntegrationKind::ListenBrainz.index()]
                .account
                .as_deref(),
            Some("fake-listener")
        );
    }

    #[test]
    fn an_empty_token_is_refused() {
        let fake = FakeIntegrations::default();
        assert!(pollster::block_on(fake.save_listenbrainz_token("  ".to_string())).is_err());
    }

    #[test]
    fn the_lastfm_flow_needs_its_two_steps_in_order() {
        let fake = FakeIntegrations::new(FakeIntegrationsState::Connected);
        assert!(pollster::block_on(fake.complete_lastfm_auth()).is_err());

        let url = pollster::block_on(fake.begin_lastfm_auth()).unwrap();
        assert!(url.starts_with("https://www.last.fm/api/auth/"), "{url}");
        assert_eq!(
            pollster::block_on(fake.complete_lastfm_auth()).unwrap(),
            "fake-scrobbler"
        );
    }

    #[test]
    fn a_change_reaches_a_subscriber() {
        let fake = FakeIntegrations::new(FakeIntegrationsState::Connected);
        let updates = fake.subscribe();
        let _ = pollster::block_on(fake.save_listenbrainz_token("a-token".to_string()));
        let reports = updates.try_recv().expect("the change is announced");
        assert_eq!(reports.len(), IntegrationKind::ALL.len());
    }
}
