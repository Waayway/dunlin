use std::sync::mpsc::{Receiver, channel};

use crate::IntegrationHealth as Health;
use crate::{BoxFuture, IntegrationKind, IntegrationReport};

/// What the settings page may ask of the desktop integrations.
///
/// One more trait in the `Services` facade, for the same reason as every other one: the
/// page has to check a ListenBrainz token over the network, run Last.fm's three-step
/// desktop authorisation and delete a secret from the keyring, and none of that may be
/// compiled into `app-ui`. The `dunlin` binary implements it over the `integrations`
/// crate; `app-fakes` implements it for `--fake` screenshots and tests.
///
/// Every method is either a plain value (so a repaint costs nothing) or returns a future
/// the caller awaits, because each of the others is an HTTP round trip or a keyring
/// access that must not happen on the thread that is drawing.
pub trait IntegrationsControl: Send + Sync {
    /// One report per [`IntegrationKind`], in `IntegrationKind::ALL` order.
    fn reports(&self) -> Vec<IntegrationReport>;

    /// Every later change, as a stream: Discord may connect minutes after start-up, and a
    /// scrobbler's queue drains in the background.
    fn subscribe(&self) -> Receiver<Vec<IntegrationReport>>;

    /// Checks a ListenBrainz token with the service and, if it is good, stores it in the
    /// keyring and (re)starts the integration. Answers with the account name the token
    /// belongs to, or a message to show. The token itself is never echoed back.
    fn save_listenbrainz_token(&self, token: String) -> BoxFuture<'static, Result<String, String>>;

    /// Deletes the stored ListenBrainz token. A keyring round trip, so like the network
    /// calls above this must not run on the thread that is drawing.
    fn forget_listenbrainz_token(&self) -> BoxFuture<'static, Result<(), String>>;

    /// Last.fm, steps one and two: fetches a request token and answers with the URL the
    /// user has to authorise in a browser.
    fn begin_lastfm_auth(&self) -> BoxFuture<'static, Result<String, String>>;

    /// Last.fm, step three: turns the authorised request token into a session, stores it
    /// and answers with the account name.
    fn complete_lastfm_auth(&self) -> BoxFuture<'static, Result<String, String>>;

    /// Deletes the stored Last.fm session key and user name. Also a keyring round trip.
    fn forget_lastfm_session(&self) -> BoxFuture<'static, Result<(), String>>;
}

/// An `IntegrationsControl` with nothing behind it: every integration reports itself off
/// and every action says so. What a headless run, a test and `--fake` without
/// `--fake-integrations` use, so `Services` always has one and no caller has to check.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoIntegrations;

impl NoIntegrations {
    /// The message every action answers with, so a UI test can assert on it.
    pub const UNAVAILABLE: &'static str = "the desktop integrations are not running";
}

impl IntegrationsControl for NoIntegrations {
    fn reports(&self) -> Vec<IntegrationReport> {
        IntegrationKind::ALL
            .iter()
            .map(|kind| {
                IntegrationReport::new(*kind, Health::Disabled).with_detail(Self::UNAVAILABLE)
            })
            .collect()
    }

    fn subscribe(&self) -> Receiver<Vec<IntegrationReport>> {
        // Nothing will ever change, so the sender is dropped at once: a reader sees the
        // stream end rather than waiting forever.
        let (_sender, receiver) = channel();
        receiver
    }

    fn save_listenbrainz_token(
        &self,
        _token: String,
    ) -> BoxFuture<'static, Result<String, String>> {
        Box::pin(async { Err(Self::UNAVAILABLE.to_string()) })
    }

    fn forget_listenbrainz_token(&self) -> BoxFuture<'static, Result<(), String>> {
        Box::pin(async { Err(Self::UNAVAILABLE.to_string()) })
    }

    fn begin_lastfm_auth(&self) -> BoxFuture<'static, Result<String, String>> {
        Box::pin(async { Err(Self::UNAVAILABLE.to_string()) })
    }

    fn complete_lastfm_auth(&self) -> BoxFuture<'static, Result<String, String>> {
        Box::pin(async { Err(Self::UNAVAILABLE.to_string()) })
    }

    fn forget_lastfm_session(&self) -> BoxFuture<'static, Result<(), String>> {
        Box::pin(async { Err(Self::UNAVAILABLE.to_string()) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_running_reports_four_disabled_integrations() {
        let reports = NoIntegrations.reports();
        assert_eq!(reports.len(), IntegrationKind::ALL.len());
        for report in reports {
            assert_eq!(report.health, Health::Disabled);
            assert_eq!(report.detail, NoIntegrations::UNAVAILABLE);
        }
    }

    #[test]
    fn every_action_says_there_is_nothing_to_act_on() {
        assert!(pollster::block_on(NoIntegrations.forget_listenbrainz_token()).is_err());
        assert!(pollster::block_on(NoIntegrations.forget_lastfm_session()).is_err());
        assert_eq!(
            pollster::block_on(NoIntegrations.save_listenbrainz_token("t".to_string())),
            Err(NoIntegrations::UNAVAILABLE.to_string())
        );
        assert!(pollster::block_on(NoIntegrations.begin_lastfm_auth()).is_err());
        assert!(pollster::block_on(NoIntegrations.complete_lastfm_auth()).is_err());
    }

    #[test]
    fn its_status_stream_ends_rather_than_hanging() {
        assert!(NoIntegrations.subscribe().recv().is_err());
    }
}
