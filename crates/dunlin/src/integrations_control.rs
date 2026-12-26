//! The settings page's seam onto the running integrations.

use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};

use app_core::{
    BoxFuture, IntegrationHealth as Health, IntegrationKind, IntegrationReport, IntegrationsControl,
};
use app_settings::SettingsHub;
use integrations::lastfm::{Credentials, LastfmAuth};
use integrations::listenbrainz::ListenBrainzClient;
use integrations::presence::app_id_from_env;
use integrations::{IntegrationState, IntegrationsHandle, SecretStore, keys};

use crate::integrations_runtime::lock;
use crate::os_media::{LastEventTracker, OsMediaStatus};

/// D-27: a missing API key or app id used to name the environment variable and the docs
/// page to set it in ("set DUNLIN_DISCORD_APP_ID (see docs/integrations.md)"), which is
/// developer material in a screen the owner reads. Those variables are still how the
/// owner's own build sets them; the UI just no longer explains how.
const NOT_AVAILABLE: &str = "Not available in this build.";

/// `app_core::IntegrationsControl` over the real `integrations` crate: the statuses the
/// settings page shows, and the four actions it offers (check a ListenBrainz token,
/// authorise Last.fm, disconnect either).
///
/// Every network call goes to the app's background Tokio runtime through
/// `spawn_blocking`, because the `integrations` clients are deliberately *blocking*
/// reqwest ones: `spawn_blocking` is the pool meant for exactly that, so a ten-second
/// HTTP timeout parks a thread from that pool instead of a reactor worker that the
/// country-code refresh and the play reporter also need.
pub struct AppIntegrationsControl {
    inner: Arc<Inner>,
}

struct Inner {
    handle: Arc<Mutex<IntegrationsHandle>>,
    secrets: Arc<dyn SecretStore>,
    settings: Arc<SettingsHub>,
    runtime: tokio::runtime::Handle,
    /// The Last.fm request token between "Connect" and "I have authorized", exactly as
    /// the desktop flow needs it. Not a secret on its own (it is useless without the
    /// API secret) and it never leaves this process.
    lastfm_request_token: Mutex<Option<String>>,
    /// The ListenBrainz account name a successful check reported. Not persisted: the
    /// token is what identifies the user, and asking the service again is one HTTP call
    /// the user triggers with the button.
    listenbrainz_account: Mutex<Option<String>>,
    /// On macOS, what `os_media::install` found at startup — overrides the Mpris row's
    /// status below, since that integration never actually runs there (see
    /// `os_media_report`). `NotApplicable` everywhere else, which leaves the row exactly
    /// as `integrations::IntegrationsHandle` already reports it (Linux's real MPRIS).
    os_media: OsMediaStatus,
    /// When a media key, headset button or Control Center command last reached this
    /// process — `os_media::runtime`'s event pump is the only writer. Always real, even
    /// where nothing ever writes to it, so the row has one thing to ask regardless of
    /// platform.
    os_media_last_event: Arc<LastEventTracker>,
}

impl AppIntegrationsControl {
    pub fn new(
        handle: Arc<Mutex<IntegrationsHandle>>,
        secrets: Arc<dyn SecretStore>,
        settings: Arc<SettingsHub>,
        runtime: tokio::runtime::Handle,
        os_media: OsMediaStatus,
        os_media_last_event: Arc<LastEventTracker>,
    ) -> Self {
        Self {
            inner: Arc::new(Inner {
                handle,
                secrets,
                settings,
                runtime,
                lastfm_request_token: Mutex::new(None),
                listenbrainz_account: Mutex::new(None),
                os_media,
                os_media_last_event,
            }),
        }
    }
}

impl Inner {
    fn secret(&self, key: &str) -> Option<String> {
        self.secrets
            .get(key)
            .ok()
            .flatten()
            .filter(|value| !value.is_empty())
    }

    fn reports(&self) -> Vec<IntegrationReport> {
        let handle = lock(&self.handle);
        let config = handle.config().clone();
        let discord_connected = handle.discord_connected();
        let statuses: Vec<_> = handle.statuses().to_vec();
        let stats: Vec<_> = [IntegrationKind::ListenBrainz, IntegrationKind::Lastfm]
            .iter()
            .map(|kind| handle.scrobble_stats(*kind))
            .collect();
        drop(handle);

        statuses
            .iter()
            .map(|status| {
                let mut report = match &status.state {
                    IntegrationState::Running => {
                        IntegrationReport::new(status.kind, Health::Running)
                            .with_detail(running_detail(status.kind, discord_connected))
                    }
                    IntegrationState::Disabled => {
                        IntegrationReport::new(status.kind, Health::Disabled).with_detail("Off")
                    }
                    IntegrationState::NotConfigured(message) => {
                        IntegrationReport::new(status.kind, Health::NotConfigured)
                            .with_detail(needs_setup_detail(status.kind, message))
                    }
                    IntegrationState::Failed(message) => {
                        IntegrationReport::new(status.kind, Health::Failed).with_detail(message)
                    }
                };
                match status.kind {
                    IntegrationKind::ListenBrainz => {
                        report.connected = self.secret(keys::LISTENBRAINZ_TOKEN).is_some();
                        report.account = self.lastfm_or_listenbrainz_account(status.kind);
                        if let Some(stats) = stats[0].as_ref() {
                            report.queued = stats.queued();
                            report.last_submitted = stats.last_submitted();
                        }
                    }
                    IntegrationKind::Lastfm => {
                        report.env_ready = Credentials::from_env().is_ok();
                        report.connected = self.secret(keys::LASTFM_SESSION_KEY).is_some();
                        report.account = self.lastfm_or_listenbrainz_account(status.kind);
                        if let Some(stats) = stats[1].as_ref() {
                            report.queued = stats.queued();
                            report.last_submitted = stats.last_submitted();
                        }
                    }
                    IntegrationKind::Discord => {
                        report.env_ready = app_id_from_env(&config.presence).is_ok();
                    }
                    IntegrationKind::Mpris => {
                        if let Some((health, detail)) =
                            os_media_report(&self.os_media, self.os_media_last_event.describe())
                        {
                            report.health = health;
                            report.detail = detail;
                        }
                    }
                }
                report
            })
            .collect()
    }

    fn lastfm_or_listenbrainz_account(&self, kind: IntegrationKind) -> Option<String> {
        match kind {
            IntegrationKind::Lastfm => self.secret(keys::LASTFM_USERNAME),
            IntegrationKind::ListenBrainz => guarded(&self.listenbrainz_account).clone(),
            _ => None,
        }
    }

    /// Runs a blocking call on the background runtime's blocking pool.
    fn call<T: Send + 'static>(
        &self,
        work: impl FnOnce() -> Result<T, String> + Send + 'static,
    ) -> BoxFuture<'static, Result<T, String>> {
        let joined = self.runtime.spawn_blocking(work);
        Box::pin(async move {
            match joined.await {
                Ok(result) => result,
                Err(err) => Err(format!("the background task stopped: {err}")),
            }
        })
    }
}

/// What a running integration should say about itself.
fn running_detail(kind: IntegrationKind, discord_connected: Option<bool>) -> String {
    match kind {
        IntegrationKind::Mpris => "Running: media keys and the desktop widget can control Dunlin",
        IntegrationKind::ListenBrainz | IntegrationKind::Lastfm => "Running: listens are submitted",
        IntegrationKind::Discord => match discord_connected {
            Some(true) => "Connected to Discord",
            // Not an error: the service reconnects by itself (15 s up to 5 minutes).
            _ => "Discord is not running; it will connect by itself when it is",
        },
    }
    .to_string()
}

/// `NotConfigured` messages come from the integrations' own errors, which name the crate
/// ("scrobbling: Last.fm is not configured"). The settings page needs to tell the user
/// something more specific than that — except for the two environment-variable cases
/// (D-27), where there is nothing the owner can act on from inside the app.
fn needs_setup_detail(kind: IntegrationKind, message: &str) -> String {
    match kind {
        IntegrationKind::Mpris => mpris_not_configured_detail(),
        IntegrationKind::ListenBrainz => "Paste a user token below to start".to_string(),
        IntegrationKind::Lastfm if Credentials::from_env().is_err() => NOT_AVAILABLE.to_string(),
        IntegrationKind::Lastfm => "Not authorised yet".to_string(),
        IntegrationKind::Discord => NOT_AVAILABLE.to_string(),
        #[allow(unreachable_patterns, reason = "kept honest if a kind is added")]
        _ => message.to_string(),
    }
}

/// Linux: the real reason, in words a user without a D-Bus background can act on (open a
/// terminal, check a session is running) rather than "no session bus".
#[cfg(not(windows))]
fn mpris_not_configured_detail() -> String {
    "No session bus: the desktop's own media controls are unavailable".to_string()
}

/// Windows has no session bus to speak of — `MprisError::Unsupported` reaches here for
/// the same reason it does on macOS, but unlike macOS (overridden by `os_media_report`
/// once `os_media::install` actually runs) nothing else corrects the wording, so it must
/// be right on its own: no D-Bus vocabulary, and no claim that a toggle would fix it.
#[cfg(windows)]
fn mpris_not_configured_detail() -> String {
    "Media keys are not supported on Windows yet".to_string()
}

/// Overrides the Mpris row's health and detail with what `os_media::install` found, on
/// the OSes where that is what actually runs media keys and the Now Playing widget —
/// `integrations::IntegrationsHandle` itself always reports that integration
/// `Unsupported` there, regardless of the toggle, because it has no D-Bus to try.
/// `None` on every other OS, which leaves `running_detail`/`needs_setup_detail`'s own
/// Mpris text (Linux's real MPRIS status) untouched.
///
/// `last_event` (`os_media::LastEventTracker::describe`) is appended to a `Registered`
/// row so the owner can tell "it works" from "it says it registered but nothing has ever
/// come through" without a terminal — exactly the distinction the probe in
/// `examples/media_keys_probe.rs` and `docs/macos-build.md` walk through.
fn os_media_report(status: &OsMediaStatus, last_event: Option<String>) -> Option<(Health, String)> {
    match status {
        OsMediaStatus::NotApplicable => None,
        OsMediaStatus::Registered => {
            let detail =
                "Active: media keys, headset buttons and Control Center can control Dunlin";
            Some((
                Health::Running,
                match last_event {
                    Some(last_event) => format!("{detail} — {last_event}"),
                    None => detail.to_string(),
                },
            ))
        }
        OsMediaStatus::Failed(reason) => Some((
            Health::Failed,
            format!("OS media controls could not be registered: {reason}"),
        )),
    }
}

fn guarded<T>(value: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    match value.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

impl IntegrationsControl for AppIntegrationsControl {
    fn reports(&self) -> Vec<IntegrationReport> {
        self.inner.reports()
    }

    /// Bridges the integrations' status stream to this crate's reports.
    ///
    /// One thread per subscriber (there is one: the settings page), because the hub hands
    /// out a blocking `std::sync::mpsc::Receiver` and the reports have to be recomputed
    /// from the keyring and the queue stats when a status changes.
    fn subscribe(&self) -> Receiver<Vec<IntegrationReport>> {
        let statuses = lock(&self.inner.handle).subscribe();
        let (sender, receiver) = channel();
        let inner = Arc::clone(&self.inner);
        if let Err(err) = std::thread::Builder::new()
            .name("dunlin-integration-reports".to_string())
            .spawn(move || {
                while statuses.recv().is_ok() {
                    if sender.send(inner.reports()).is_err() {
                        break;
                    }
                }
            })
        {
            tracing::warn!(%err, "no status stream: the settings page will not live-update");
        }
        receiver
    }

    fn save_listenbrainz_token(&self, token: String) -> BoxFuture<'static, Result<String, String>> {
        let inner = Arc::clone(&self.inner);
        let config = inner.settings.current().integrations.listenbrainz;
        self.inner.call(move || {
            let token = token.trim().to_string();
            if token.is_empty() {
                return Err("Paste a token first".to_string());
            }
            let client = ListenBrainzClient::new(&config, &token)
                .map_err(|err| format!("ListenBrainz refused the token: {err}"))?;
            let account = client
                .validate_token()
                .map_err(|err| format!("ListenBrainz refused the token: {err}"))?;
            inner
                .secrets
                .set(keys::LISTENBRAINZ_TOKEN, &token)
                .map_err(|err| format!("the token could not be saved: {err}"))?;
            *guarded(&inner.listenbrainz_account) = Some(account.clone());
            // The config did not change, so only a reload picks the new token up.
            lock(&inner.handle).reload(IntegrationKind::ListenBrainz);
            Ok(account)
        })
    }

    fn forget_listenbrainz_token(&self) -> BoxFuture<'static, Result<(), String>> {
        let inner = Arc::clone(&self.inner);
        self.inner.call(move || {
            inner
                .secrets
                .delete(keys::LISTENBRAINZ_TOKEN)
                .map_err(|err| format!("the token could not be removed: {err}"))?;
            *guarded(&inner.listenbrainz_account) = None;
            lock(&inner.handle).reload(IntegrationKind::ListenBrainz);
            Ok(())
        })
    }

    fn begin_lastfm_auth(&self) -> BoxFuture<'static, Result<String, String>> {
        let inner = Arc::clone(&self.inner);
        let config = inner.settings.current().integrations.lastfm;
        self.inner.call(move || {
            let credentials = Credentials::from_env().map_err(|_| NOT_AVAILABLE.to_string())?;
            let auth = LastfmAuth::new(&config, credentials)
                .map_err(|err| format!("Last.fm could not be reached: {err}"))?;
            let token = auth
                .request_token()
                .map_err(|err| format!("Last.fm could not be reached: {err}"))?;
            let url = auth.authorize_url(&token);
            *guarded(&inner.lastfm_request_token) = Some(token);
            Ok(url)
        })
    }

    fn complete_lastfm_auth(&self) -> BoxFuture<'static, Result<String, String>> {
        let inner = Arc::clone(&self.inner);
        let config = inner.settings.current().integrations.lastfm;
        let token = guarded(&self.inner.lastfm_request_token).clone();
        self.inner.call(move || {
            let token = token.ok_or_else(|| "Press Connect first".to_string())?;
            let credentials = Credentials::from_env().map_err(|_| NOT_AVAILABLE.to_string())?;
            let auth = LastfmAuth::new(&config, credentials)
                .map_err(|err| format!("Last.fm could not be reached: {err}"))?;
            let session = auth.fetch_session(&token).map_err(|err| {
                format!("Last.fm did not accept the authorisation (allow access first): {err}")
            })?;
            inner
                .secrets
                .set(keys::LASTFM_SESSION_KEY, &session.key)
                .map_err(|err| format!("the session could not be saved: {err}"))?;
            let _ = inner.secrets.set(keys::LASTFM_USERNAME, &session.username);
            *guarded(&inner.lastfm_request_token) = None;
            lock(&inner.handle).reload(IntegrationKind::Lastfm);
            Ok(session.username)
        })
    }

    fn forget_lastfm_session(&self) -> BoxFuture<'static, Result<(), String>> {
        let inner = Arc::clone(&self.inner);
        self.inner.call(move || {
            inner
                .secrets
                .delete(keys::LASTFM_SESSION_KEY)
                .map_err(|err| format!("the session could not be removed: {err}"))?;
            // The name is stored next to the key so both go together.
            let _ = inner.secrets.delete(keys::LASTFM_USERNAME);
            *guarded(&inner.lastfm_request_token) = None;
            lock(&inner.handle).reload(IntegrationKind::Lastfm);
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;
    use integrations::MemorySecretStore;

    fn control() -> AppIntegrationsControl {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .expect("a current-thread runtime needs no reactor here");
        // Leaked on purpose: the handle must outlive the control, and this is a test.
        let runtime = Box::leak(Box::new(runtime));
        AppIntegrationsControl::new(
            Arc::new(Mutex::new(IntegrationsHandle::default())),
            Arc::new(MemorySecretStore::new()),
            Arc::new(app_settings::SettingsHub::load(Box::new(
                app_settings::MemoryStore::new(),
            ))),
            runtime.handle().clone(),
            OsMediaStatus::NotApplicable,
            Arc::new(LastEventTracker::new()),
        )
    }

    #[test]
    fn with_nothing_running_every_row_is_off_and_none_is_connected() {
        let reports = control().reports();
        assert_eq!(reports.len(), IntegrationKind::ALL.len());
        for (report, kind) in reports.iter().zip(IntegrationKind::ALL) {
            assert_eq!(report.kind, kind);
            assert_eq!(report.health, Health::Disabled);
            assert!(!report.connected, "{kind:?}");
            assert_eq!(report.queued, 0);
        }
    }

    #[test]
    fn a_saved_token_shows_up_as_connected() {
        let control = control();
        control
            .inner
            .secrets
            .set(keys::LISTENBRAINZ_TOKEN, "a-token")
            .unwrap();
        let reports = control.reports();
        assert!(reports[IntegrationKind::ListenBrainz.index()].connected);
        // And forgetting it again makes it not connected, with no account left behind.
        pollster::block_on(control.forget_listenbrainz_token()).unwrap();
        let reports = control.reports();
        assert!(!reports[IntegrationKind::ListenBrainz.index()].connected);
        assert_eq!(reports[IntegrationKind::ListenBrainz.index()].account, None);
    }

    #[test]
    fn a_stored_lastfm_name_is_shown_and_cleared_with_the_session() {
        let control = control();
        control
            .inner
            .secrets
            .set(keys::LASTFM_SESSION_KEY, "session")
            .unwrap();
        control
            .inner
            .secrets
            .set(keys::LASTFM_USERNAME, "someone")
            .unwrap();

        let reports = control.reports();
        let lastfm = &reports[IntegrationKind::Lastfm.index()];
        assert!(lastfm.connected);
        assert_eq!(lastfm.account.as_deref(), Some("someone"));

        pollster::block_on(control.forget_lastfm_session()).unwrap();
        let reports = control.reports();
        assert!(!reports[IntegrationKind::Lastfm.index()].connected);
        assert_eq!(reports[IntegrationKind::Lastfm.index()].account, None);
    }

    #[test]
    fn an_empty_token_is_refused_without_a_request() {
        let control = control();
        let error = pollster::block_on(control.save_listenbrainz_token("   ".to_string()))
            .expect_err("an empty token cannot be checked");
        assert_eq!(error, "Paste a token first");
    }

    #[test]
    fn finishing_the_lastfm_flow_before_starting_it_says_so() {
        let control = control();
        let error = pollster::block_on(control.complete_lastfm_auth())
            .expect_err("there is no request token yet");
        // Either "press Connect first" or the missing-API-key message is correct here;
        // which one depends on whether the host has the key in its environment.
        assert!(
            error == "Press Connect first" || error == NOT_AVAILABLE,
            "{error}"
        );
    }

    #[test]
    fn a_running_discord_row_says_whether_discord_is_there() {
        assert!(running_detail(IntegrationKind::Discord, Some(true)).contains("Connected"));
        assert!(
            running_detail(IntegrationKind::Discord, Some(false))
                .contains("Discord is not running")
        );
        assert!(running_detail(IntegrationKind::Discord, None).contains("Discord is not running"));
    }

    #[test]
    fn a_setup_message_tells_the_user_what_to_do_rather_than_naming_the_crate() {
        let message = needs_setup_detail(
            IntegrationKind::ListenBrainz,
            "scrobbling: ListenBrainz is not configured",
        );
        assert_eq!(message, "Paste a user token below to start");
        // D-27: no environment variable name or docs path in owner-visible text.
        assert_eq!(
            needs_setup_detail(IntegrationKind::Discord, "presence: not configured"),
            NOT_AVAILABLE,
        );
    }

    /// Off Windows, `MprisError::NoSessionBus`/`Unsupported` both funnel through the same
    /// wording — correct for Linux without a session bus; masked on macOS the moment
    /// `os_media_report` has something to say instead (F-18).
    #[cfg(not(windows))]
    #[test]
    fn the_mpris_setup_message_names_the_session_bus() {
        assert!(
            needs_setup_detail(IntegrationKind::Mpris, "mpris: no session bus")
                .contains("session bus")
        );
    }

    /// Windows has no session bus at all, so the generic wording would be developer
    /// vocabulary about a concept that does not exist there (F-18).
    #[cfg(windows)]
    #[test]
    fn on_windows_the_mpris_setup_message_says_media_keys_are_unsupported() {
        let message = needs_setup_detail(IntegrationKind::Mpris, "mpris: unsupported on this OS");
        assert_eq!(message, "Media keys are not supported on Windows yet");
        assert!(!message.contains("session bus"));
    }

    #[test]
    fn not_applicable_leaves_the_mpris_row_as_integrations_reports_it() {
        assert_eq!(os_media_report(&OsMediaStatus::NotApplicable, None), None);
    }

    #[test]
    fn a_registered_os_media_controls_row_reads_active_with_no_event_yet() {
        let (health, detail) = os_media_report(&OsMediaStatus::Registered, None).unwrap();
        assert_eq!(health, Health::Running);
        assert!(detail.contains("Active"));
    }

    #[test]
    fn a_registered_row_appends_the_last_event_line_when_there_is_one() {
        let (health, detail) = os_media_report(
            &OsMediaStatus::Registered,
            Some("last OS media key received: Toggle, 3 s ago".to_string()),
        )
        .unwrap();
        assert_eq!(health, Health::Running);
        assert!(detail.contains("Active"));
        assert!(detail.contains("last OS media key received: Toggle, 3 s ago"));
    }

    #[test]
    fn a_failed_registration_names_the_reason_instead_of_session_bus_wording() {
        let (health, detail) = os_media_report(
            &OsMediaStatus::Failed("no main-thread owner".to_string()),
            None,
        )
        .unwrap();
        assert_eq!(health, Health::Failed);
        assert!(detail.contains("no main-thread owner"));
        assert!(!detail.contains("session bus"));
    }

    #[test]
    fn a_registered_backend_overrides_the_mpris_row_in_a_full_report() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .expect("a current-thread runtime needs no reactor here");
        let runtime = Box::leak(Box::new(runtime));
        let last_event = Arc::new(LastEventTracker::new());
        last_event.record_at(crate::os_media::OsMediaEvent::Toggle, Instant::now());
        let control = AppIntegrationsControl::new(
            Arc::new(Mutex::new(IntegrationsHandle::default())),
            Arc::new(MemorySecretStore::new()),
            Arc::new(app_settings::SettingsHub::load(Box::new(
                app_settings::MemoryStore::new(),
            ))),
            runtime.handle().clone(),
            OsMediaStatus::Registered,
            last_event,
        );
        let reports = control.reports();
        let mpris = &reports[IntegrationKind::Mpris.index()];
        assert_eq!(mpris.health, Health::Running);
        assert!(mpris.detail.contains("Active"));
        assert!(mpris.detail.contains("last OS media key received: Toggle"));
    }
}
