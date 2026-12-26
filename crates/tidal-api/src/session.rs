use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard};

use app_core::login_state::{self, LoginEvent};
use app_core::{BoxFuture, CoreError, LoginState, Session};
use app_store::SessionStore;

use crate::browser_opener::{BrowserOpener, SystemBrowserOpener};
use crate::client_handle::ClientHandle;
use crate::error::TidalApiError;

struct PendingDeviceLogin {
    device_code: String,
    expires_in: u64,
    interval: u64,
}

struct Inner {
    state: LoginState,
    subscribers: Vec<Sender<LoginState>>,
    pending_device: Option<PendingDeviceLogin>,
}

/// `app_core::Session` over the `tidlers` client: PKCE login in the browser (default),
/// device-code login (fallback, capped at Lossless by TIDAL's own OAuth-client policy —
/// see `docs/research/tidal-library-notes.md`), token refresh, and session save/restore
/// through an `app_store::SessionStore`. This is the only place `tidlers` types are
/// named directly (`ClientHandle` wraps the shared client for `TidalCatalog`/
/// `TidalLibrary` too, constructed here and exposed via [`TidalSession::handle`]).
pub struct TidalSession {
    handle: Arc<ClientHandle>,
    inner: Mutex<Inner>,
    browser: Box<dyn BrowserOpener>,
}

impl TidalSession {
    pub fn new(store: Arc<dyn SessionStore>) -> Self {
        Self::with_browser_opener(store, Box::new(SystemBrowserOpener))
    }

    pub fn with_browser_opener(
        store: Arc<dyn SessionStore>,
        browser: Box<dyn BrowserOpener>,
    ) -> Self {
        // Before the first `tidlers` client exists, because a `RequestClient` clones the
        // installed HTTP client as it is constructed. Idempotent, and a failure is not
        // worth refusing to build a session over: it leaves `tidlers` on reqwest's own
        // client, which is what every build did before this phase.
        match crate::install_http_client() {
            Ok(outcome) => tracing::debug!(?outcome, "the TIDAL API's HTTPS client"),
            Err(error) => {
                tracing::error!(%error, "the TIDAL API is on reqwest's default HTTPS client")
            }
        }
        let client = tidlers::TidalClient::new(&tidlers::auth::TidalAuth::with_pkce());
        Self {
            handle: Arc::new(ClientHandle::new(client, store)),
            inner: Mutex::new(Inner {
                state: LoginState::LoggedOut,
                subscribers: Vec::new(),
                pending_device: None,
            }),
            browser,
        }
    }

    /// The handle `TidalCatalog`/`TidalLibrary` should be built with, so a token
    /// this session obtains is immediately visible to them.
    pub fn handle(&self) -> Arc<ClientHandle> {
        self.handle.clone()
    }

    /// Refreshes the cached country code from TIDAL (catalog calls are country-scoped,
    /// so this is needed after `restore`). A real network call — deliberately *not*
    /// folded into `restore` itself (which must stay network-free to be unit-testable on
    /// an agent host with no TIDAL access); call it once after a successful `restore` at
    /// real startup. Not exercised by this crate's own tests.
    pub async fn refresh_country_code(&self) -> Result<(), TidalApiError> {
        let mut client = self.handle.snapshot();
        client
            .refresh_user_info()
            .await
            .map_err(|err| TidalApiError::Client(crate::error::error_chain(&err)))?;
        // Only `user_info`, not the whole client: a concurrent token refresh must not
        // have its own `session` write clobbered by this call's stale pre-network
        // clone, or vice versa (`ClientHandle::replace_session`'s own doc comment).
        self.handle.replace_user_info(client.user_info);
        Ok(())
    }

    fn lock_inner(&self) -> MutexGuard<'_, Inner> {
        match self.inner.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    fn apply(&self, event: LoginEvent) {
        let mut inner = self.lock_inner();
        inner.state = login_state::reduce(&inner.state, event);
        let snapshot = inner.state.clone();
        inner
            .subscribers
            .retain(|sender| sender.send(snapshot.clone()).is_ok());
    }

    async fn do_start_login(&self) -> Result<(), TidalApiError> {
        let mut client = tidlers::TidalClient::new(&tidlers::auth::TidalAuth::with_pkce());
        let url = client
            .initiate_pkce_login()
            .map_err(|err| TidalApiError::Client(crate::error::error_chain(&err)))?;
        self.handle.replace(client);
        self.browser.open(&url)?;
        self.apply(LoginEvent::BrowserLoginStarted { url });
        Ok(())
    }

    async fn do_start_device_login(&self) -> Result<(), TidalApiError> {
        let client = tidlers::TidalClient::new(&tidlers::auth::TidalAuth::with_oauth());
        let link = client
            .get_oauth_link()
            .await
            .map_err(|err| TidalApiError::Client(crate::error::error_chain(&err)))?;
        let link_url = with_scheme(&link.verification_uri_complete);
        // Best effort: the link is also shown on screen, so a failed launch is not fatal.
        let _ = self.browser.open(&link_url);
        self.handle.replace(client);
        self.lock_inner().pending_device = Some(PendingDeviceLogin {
            device_code: link.device_code.clone(),
            expires_in: link.expires_in,
            interval: link.interval,
        });
        self.apply(LoginEvent::DeviceCodeReceived {
            url: link_url,
            user_code: link.user_code,
        });
        Ok(())
    }

    async fn do_finish_login(&self, redirect_url: String) -> Result<(), TidalApiError> {
        let mut client = self.handle.snapshot();
        match client.finish_pkce_login(&redirect_url).await {
            Ok(()) => {
                let user = client
                    .user_info
                    .clone()
                    .map(|user| user.username)
                    .unwrap_or_default();
                self.handle.replace(client);
                self.handle.persist()?;
                self.apply(LoginEvent::LoggedIn { user });
                Ok(())
            }
            Err(err) => {
                let reason = err.to_string();
                self.apply(LoginEvent::Failed {
                    reason: reason.clone(),
                });
                Err(TidalApiError::Client(reason))
            }
        }
    }

    async fn do_poll_device_login(&self) -> Result<(), TidalApiError> {
        let pending = self
            .lock_inner()
            .pending_device
            .take()
            .ok_or(TidalApiError::NoPendingDeviceLogin)?;
        let mut client = self.handle.snapshot();
        match client
            .wait_for_oauth(
                &pending.device_code,
                pending.expires_in,
                pending.interval,
                None,
            )
            .await
        {
            Ok(response) => {
                self.handle.replace(client);
                self.handle.persist()?;
                self.apply(LoginEvent::LoggedIn {
                    user: response.user.username,
                });
                Ok(())
            }
            Err(err) => {
                let reason = err.to_string();
                self.apply(LoginEvent::Failed {
                    reason: reason.clone(),
                });
                Err(TidalApiError::Client(reason))
            }
        }
    }

    /// Local only, deliberately: signing out should never wait on the network.
    async fn do_logout(&self) -> Result<(), TidalApiError> {
        self.handle.clear_store()?;
        self.handle.replace(tidlers::TidalClient::new(
            &tidlers::auth::TidalAuth::with_pkce(),
        ));
        self.lock_inner().pending_device = None;
        self.apply(LoginEvent::LoggedOut);
        Ok(())
    }

    /// Local only, deliberately: just deserializes the saved blob. Refreshing the
    /// country code is a separate, explicit network call (`refresh_country_code`).
    async fn do_restore(&self) -> Result<(), TidalApiError> {
        let Some(blob) = self.handle.load_store()? else {
            self.apply(LoginEvent::LoggedOut);
            return Ok(());
        };
        let json = String::from_utf8(blob)
            .map_err(|_| TidalApiError::Client("saved session was not valid UTF-8".to_string()))?;
        let restored = tidlers::TidalClient::from_json(&json)
            .map_err(|err| TidalApiError::Client(crate::error::error_chain(&err)))?;
        let has_token = restored.session.auth.access_token.is_some();
        let user = restored.user_info.clone();
        self.handle.replace(restored);
        if has_token {
            self.apply(LoginEvent::LoggedIn {
                user: user.map(|user| user.username).unwrap_or_default(),
            });
        } else {
            self.apply(LoginEvent::LoggedOut);
        }
        Ok(())
    }
}

impl Session for TidalSession {
    fn state(&self) -> LoginState {
        self.lock_inner().state.clone()
    }

    fn subscribe(&self) -> Receiver<LoginState> {
        let (sender, receiver) = channel();
        self.lock_inner().subscribers.push(sender);
        receiver
    }

    fn start_login(&self) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move { self.do_start_login().await.map_err(CoreError::from) })
    }

    fn start_device_login(&self) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move { self.do_start_device_login().await.map_err(CoreError::from) })
    }

    fn finish_login(&self, redirect_url: String) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            self.do_finish_login(redirect_url)
                .await
                .map_err(CoreError::from)
        })
    }

    fn poll_device_login(&self) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move { self.do_poll_device_login().await.map_err(CoreError::from) })
    }

    fn logout(&self) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move { self.do_logout().await.map_err(CoreError::from) })
    }

    fn restore(&self) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move { self.do_restore().await.map_err(CoreError::from) })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex as StdMutex;

    use app_store::MemoryStore;

    use super::*;

    #[derive(Default)]
    struct RecordingOpener {
        opened: StdMutex<Vec<String>>,
    }

    impl BrowserOpener for Arc<RecordingOpener> {
        fn open(&self, url: &str) -> Result<(), TidalApiError> {
            self.opened.lock().unwrap().push(url.to_string());
            Ok(())
        }
    }

    fn session_with_recording_opener() -> (TidalSession, Arc<RecordingOpener>) {
        let opener = Arc::new(RecordingOpener::default());
        let session = TidalSession::with_browser_opener(
            Arc::new(MemoryStore::new()),
            Box::new(opener.clone()),
        );
        (session, opener)
    }

    #[test]
    fn start_login_builds_a_real_authorize_url_and_opens_it() {
        let (session, opener) = session_with_recording_opener();
        pollster::block_on(session.start_login()).unwrap();

        match session.state() {
            LoginState::AwaitingBrowser { url } => {
                assert!(url.starts_with("https://login.tidal.com/authorize"));
                assert!(url.contains("code_challenge="));
            }
            other => panic!("expected AwaitingBrowser, got {other:?}"),
        }
        assert_eq!(opener.opened.lock().unwrap().len(), 1);
    }

    #[test]
    fn start_login_with_a_host_that_opens_the_browser_itself_still_publishes_the_url() {
        // The Android case: Kotlin opens the Custom Tab, the core launches nothing.
        let session = TidalSession::with_browser_opener(
            Arc::new(MemoryStore::new()),
            Box::new(crate::HostOpensBrowser),
        );
        pollster::block_on(session.start_login()).unwrap();
        match session.state() {
            LoginState::AwaitingBrowser { url } => {
                assert!(url.starts_with("https://login.tidal.com/authorize"));
            }
            other => panic!("expected AwaitingBrowser, got {other:?}"),
        }
    }

    #[test]
    fn start_login_fails_and_publishes_no_url_when_the_browser_cannot_be_launched() {
        // What the phone showed with `SystemBrowserOpener` and no `xdg-open`: the URL is only
        // stored after `open` succeeded, so the user was left with an error and no link.
        struct Missing;
        impl BrowserOpener for Missing {
            fn open(&self, _url: &str) -> Result<(), TidalApiError> {
                Err(TidalApiError::Browser(
                    "No such file or directory (os error 2)".into(),
                ))
            }
        }
        let session =
            TidalSession::with_browser_opener(Arc::new(MemoryStore::new()), Box::new(Missing));
        assert!(pollster::block_on(session.start_login()).is_err());
        assert!(!matches!(
            session.state(),
            LoginState::AwaitingBrowser { .. }
        ));
    }
    #[test]
    fn finish_login_rejects_a_redirect_url_without_a_code_before_any_network_call() {
        let (session, _opener) = session_with_recording_opener();
        let result =
            pollster::block_on(session.finish_login(
                "https://tidal.com/android/login/auth?error=access_denied".to_string(),
            ));
        assert!(result.is_err());
        assert!(matches!(session.state(), LoginState::Failed { .. }));
    }

    #[test]
    fn logout_clears_the_store_and_resets_state_without_touching_the_network() {
        let store = Arc::new(MemoryStore::new());
        store.save(b"stale-session-blob").unwrap();
        let session = TidalSession::new(store.clone());
        session.apply(LoginEvent::LoggedIn {
            user: "Thijs".to_string(),
        });

        pollster::block_on(session.logout()).unwrap();

        assert_eq!(session.state(), LoginState::LoggedOut);
        assert_eq!(store.load().unwrap(), None);
    }

    #[test]
    fn restore_with_nothing_saved_stays_logged_out() {
        let session = TidalSession::new(Arc::new(MemoryStore::new()));
        pollster::block_on(session.restore()).unwrap();
        assert_eq!(session.state(), LoginState::LoggedOut);
    }

    #[test]
    fn restore_with_a_saved_access_token_reaches_logged_in() {
        let blob = tidlers::TidalClient::new(&tidlers::auth::TidalAuth::with_access_token(
            "test-access-token".to_string(),
        ))
        .get_json();
        let store = Arc::new(MemoryStore::new());
        store.save(blob.as_bytes()).unwrap();

        let session = TidalSession::new(store);
        pollster::block_on(session.restore()).unwrap();
        assert!(matches!(session.state(), LoginState::LoggedIn { .. }));
    }

    #[test]
    fn restore_with_a_saved_session_that_has_no_token_stays_logged_out() {
        let blob = tidlers::TidalClient::new(&tidlers::auth::TidalAuth::new()).get_json();
        let store = Arc::new(MemoryStore::new());
        store.save(blob.as_bytes()).unwrap();

        let session = TidalSession::new(store);
        pollster::block_on(session.restore()).unwrap();
        assert_eq!(session.state(), LoginState::LoggedOut);
    }

    #[test]
    fn subscribers_receive_state_after_a_transition() {
        let (session, _opener) = session_with_recording_opener();
        let receiver = session.subscribe();
        pollster::block_on(session.start_login()).unwrap();
        assert!(matches!(
            receiver.try_recv().unwrap(),
            LoginState::AwaitingBrowser { .. }
        ));
    }
}

/// TIDAL returns the device-login link without a scheme (`link.tidal.com/ABCDE`); a
/// browser launcher and a clickable link both need one.
fn with_scheme(link: &str) -> String {
    if link.starts_with("http://") || link.starts_with("https://") {
        link.to_string()
    } else {
        format!("https://{link}")
    }
}

#[cfg(test)]
mod scheme_tests {
    use super::with_scheme;

    #[test]
    fn adds_https_when_missing() {
        assert_eq!(
            with_scheme("link.tidal.com/ABCDE"),
            "https://link.tidal.com/ABCDE"
        );
    }

    #[test]
    fn keeps_an_existing_scheme() {
        assert_eq!(
            with_scheme("https://link.tidal.com/X"),
            "https://link.tidal.com/X"
        );
        assert_eq!(with_scheme("http://localhost/X"), "http://localhost/X");
    }
}
